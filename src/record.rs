use crate::input::{Batch, Change, Profile};
use crossbeam_queue::ArrayQueue;
use serde::Serialize;
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::*},
        Arc,
    },
    thread,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
#[derive(Default, Clone, Copy, Serialize)]
pub struct Row {
    pub us: u64,
    pub kind: &'static str,
    pub dx: i32,
    pub dy: i32,
    pub rx: f64,
    pub ry: f64,
    pub processing_ns: u64,
    pub queued: u32,
    pub slot: u8,
    pub life: u64,
    pub action: u8,
    pub x: i32,
    pub y: i32,
}
impl Row {
    fn change(us: u64, c: Change) -> Self {
        Self {
            us,
            kind: c.phase,
            slot: c.slot,
            life: c.life,
            action: c.action,
            x: c.x,
            y: c.y,
            ..Self::default()
        }
    }
}
struct Buffer {
    queue: ArrayQueue<Row>,
    drops: AtomicU64,
    stop: AtomicBool,
}
pub struct Recorder {
    pub start: Instant,
    pub dir: PathBuf,
    buf: Arc<Buffer>,
    worker: Option<thread::JoinHandle<std::io::Result<()>>>,
}
impl Recorder {
    pub fn open(p: &Profile) -> std::io::Result<Self> {
        let start = Instant::now();
        let epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_micros();
        let dir = PathBuf::from(format!("sessions/{epoch}-stride"));
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join("profile.toml"), toml::to_string(p).unwrap())?;
        let buf = Arc::new(Buffer {
            queue: ArrayQueue::new(16384),
            drops: AtomicU64::new(0),
            stop: AtomicBool::new(false),
        });
        let b = buf.clone();
        let d = dir.clone();
        let worker = thread::spawn(move || write(b, &d, start, epoch));
        Ok(Self {
            start,
            dir,
            buf,
            worker: Some(worker),
        })
    }
    pub fn now(&self) -> u64 {
        self.start.elapsed().as_micros() as u64
    }
    pub fn push(&self, r: Row) {
        if self.buf.queue.push(r).is_err() {
            self.buf.drops.fetch_add(1, Relaxed);
        }
    }
    pub fn mark(&self, kind: &'static str) {
        self.push(Row {
            kind,
            us: self.now(),
            ..Row::default()
        })
    }
    pub fn batch(&self, r: Row, b: &Batch) {
        if r.kind != "release" {
            self.push(r);
        }
        for e in b.events() {
            self.push(Row::change(r.us, *e))
        }
        if r.kind == "release" {
            self.push(r);
        }
        if b.failed {
            self.mark("overflow")
        }
    }
}
impl Drop for Recorder {
    fn drop(&mut self) {
        self.buf.stop.store(true, Release);
        if !matches!(self.worker.take().unwrap().join(), Ok(Ok(()))) {
            eprintln!("Failed to write local input metrics")
        }
    }
}
fn clip(dir: &Path, rows: &VecDeque<Row>, at: u64) -> std::io::Result<()> {
    let mut csv = csv::Writer::from_path(dir.join(format!("marker-{at}.csv")))?;
    for r in rows
        .iter()
        .filter(|r| r.us >= at.saturating_sub(30_000_000) && r.us <= at + 10_000_000)
    {
        csv.serialize(r)?
    }
    csv.flush()
}
fn write(buf: Arc<Buffer>, dir: &Path, start: Instant, epoch: u128) -> std::io::Result<()> {
    let mut history = VecDeque::with_capacity(100_000);
    let mut pending = VecDeque::new();
    let mut markers = Vec::new();
    let mut hist = [0u64; 5001];
    let (mut count, mut errors, mut max_queue, mut rebases, mut evicted) = (0u64, 0, 0, 0, 0);
    let mut last_cam = false;
    let mut context = csv::Writer::from_path(dir.join("context.csv"))?;
    loop {
        let done = buf.stop.load(Acquire);
        while let Some(r) = buf.queue.pop() {
            match r.kind {
                "marker" => {
                    pending.push_back(r.us);
                    markers.push(r.us)
                }
                "raw" => {
                    count += 1;
                    hist[(r.processing_ns.div_ceil(1000)).min(5000) as usize] += 1;
                    max_queue = max_queue.max(r.queued)
                }
                "overflow" | "disconnect" | "absolute_mouse" | "read_error" => errors += 1,
                "up" if r.slot == 0 => last_cam = true,
                "down" if r.slot == 0 && last_cam => {
                    rebases += 1;
                    last_cam = false
                }
                "release" => last_cam = false,
                _ => {}
            }
            if !matches!(r.kind, "move" | "raw") {
                context.serialize(r)?
            }
            while history
                .front()
                .is_some_and(|x: &Row| x.us + 41_000_000 < r.us)
            {
                history.pop_front();
            }
            if history.len() >= 400_000 {
                evicted += 1;
                history.pop_front();
            }
            history.push_back(r);
        }
        let now = start.elapsed().as_micros() as u64;
        while pending
            .front()
            .is_some_and(|&at| done || now >= at + 10_000_000)
        {
            clip(dir, &history, pending.pop_front().unwrap())?
        }
        if done {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(12))
    }
    context.flush()?;
    let mut sum = 0;
    let p99 = hist.iter().position(|n| {
        sum += n;
        count > 0 && sum >= count - count / 100
    });
    let drops = buf.drops.load(Relaxed);
    let summary = serde_json::json!({"epoch_us":epoch,"duration_us":start.elapsed().as_micros(),"mouse_packets":count,
        "p99_mapper_us_capped_at_5000":p99,"transport_backlog_max":max_queue,"camera_rebases":rebases,"observed_errors":errors,
        "recorder_drops":drops,"early_evictions":evicted,"markers_us":markers,"notes":"Mapper timing excludes guest and transport. Marker windows truncate at session boundaries. High queue depth suggests transport pressure. No camera angle, aim state or display latency inferred."});
    std::fs::write(
        dir.join("summary.json"),
        serde_json::to_vec_pretty(&summary)?,
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_window() {
        let dir = std::env::temp_dir().join(format!("stride-window-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let rows = [1, 10_000_000, 40_000_000, 50_000_000, 50_000_001].map(|us| Row {
            us,
            ..Row::default()
        });
        clip(&dir, &rows.into(), 40_000_000).unwrap();
        let f = dir.join("marker-40000000.csv");
        assert_eq!(std::fs::read_to_string(&f).unwrap().lines().count(), 4);
        std::fs::remove_file(f).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
