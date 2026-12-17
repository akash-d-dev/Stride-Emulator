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
#[derive(Debug, Default, Clone, Copy, Serialize)]
pub struct Row {
    pub seq: u64,
    pub queue_us: u64,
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
#[derive(Clone)]
pub struct Trace {
    start: Instant,
    buf: Arc<Buffer>,
}
impl Trace {
    pub fn dequeued(&self, seq: u64, c: Change, queued: Instant) {
        let mut r = Row::change(self.start.elapsed().as_micros() as u64, c);
        r.kind = "dequeue";
        r.seq = seq;
        r.queue_us = queued.elapsed().as_micros() as u64;
        if self.buf.queue.push(r).is_err() {
            self.buf.drops.fetch_add(1, Relaxed);
        }
    }
}
impl Recorder {
    pub fn trace(&self) -> Trace {
        Trace {
            start: self.start,
            buf: self.buf.clone(),
        }
    }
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
        let profile = p.clone();
        let worker = thread::spawn(move || write(b, &d, start, epoch, &profile));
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
            let mut change = Row::change(r.us, *e);
            change.seq = r.seq;
            self.push(change)
        }
        if r.kind == "release" {
            self.push(r);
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
// Allocate in the recorder thread. The first block covers intermittent lab
// traffic, with room to grow up to 400k rows during continuous polling.
const INITIAL_ROWS: usize = 12_500;
const ROW_LIMIT: usize = 400_000;
fn retain(history: &mut VecDeque<Row>, r: Row) -> bool {
    while history.front().is_some_and(|x| x.us + 41_000_000 < r.us) {
        history.pop_front();
    }
    let lost = history.len() >= ROW_LIMIT;
    if lost {
        history.pop_front();
    }
    history.push_back(r);
    lost
}
fn write(
    buf: Arc<Buffer>,
    dir: &Path,
    start: Instant,
    epoch: u128,
    profile: &Profile,
) -> std::io::Result<()> {
    let mut history = VecDeque::with_capacity(INITIAL_ROWS);
    let mut peak_rows = 0;
    let mut pending = VecDeque::new();
    let mut markers = Vec::new();
    let mut focus_tail = None;
    let mut hist = [0u64; 5001];
    let (mut count, mut errors, mut max_queue, mut rebases, mut evicted) = (0u64, 0, 0, 0, 0);
    let mut lifted_camera = None;
    let (mut drag_moves, mut overflow_starts, mut left_samples) = (0u64, 0u64, 0u64);
    let mut firing = false;
    // Derived off the input thread. A press should never move MAIN after
    // handing control to LOOK, including the packet that starts LOOK.
    let mut handed_off = false;
    let mut main_seq = None;
    let mut late_main_moves = 0u64;
    let (mut mapped, mut dequeued, mut max_queue_us, mut rejected) = (0u64, 0u64, 0u64, 0u64);
    let mut delays = [0u64; 5001];
    let mut context = csv::Writer::from_path(dir.join("context.csv"))?;
    loop {
        let done = buf.stop.load(Acquire);
        while let Some(r) = buf.queue.pop() {
            if matches!(r.kind, "down" | "move" | "up") {
                mapped += 1;
                if r.action == 4 {
                    firing = r.kind != "up";
                    if r.kind == "move" {
                        drag_moves += 1;
                        main_seq = Some(r.seq);
                        late_main_moves += u64::from(handed_off);
                    } else {
                        handed_off = false;
                        main_seq = None;
                    }
                }
                if r.kind != "up" && matches!(r.action, 0 | 4) && r.x < profile.width / 2 {
                    left_samples += 1;
                }
                if r.kind == "down" && r.slot == 0 && firing && profile.drag_fire {
                    overflow_starts += 1;
                    if !handed_off {
                        late_main_moves += u64::from(main_seq == Some(r.seq));
                        handed_off = true;
                    }
                }
            }
            if matches!(r.kind, "overflow" | "disconnect" | "release_failed") {
                rejected += 1
            }
            if r.kind == "focus_check_failed" && profile.avd == "Stride37" && focus_tail.is_none() {
                pending.push_back(r.us);
                focus_tail = Some(r.us);
            }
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
                "dequeue" => {
                    dequeued += 1;
                    max_queue_us = max_queue_us.max(r.queue_us);
                    delays[r.queue_us.min(5000) as usize] += 1;
                }
                "overflow"
                | "disconnect"
                | "absolute_mouse"
                | "read_error"
                | "release_failed"
                | "mouse_capture_failed"
                | "mouse_capture_lost"
                | "focus_check_failed"
                | "monitor_failed"
                | "stream_incomplete" => errors += 1,
                "up" if r.slot == 0 => lifted_camera = Some(r.seq),
                "down" if r.slot == 0 => {
                    rebases += u64::from(lifted_camera.take() == Some(r.seq));
                }
                "release" => {
                    lifted_camera = None;
                    firing = false;
                }
                _ => {}
            }
            if !matches!(r.kind, "move" | "raw" | "dequeue") {
                context.serialize(r)?
            }
            evicted += u64::from(retain(&mut history, r));
            peak_rows = peak_rows.max(history.len());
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
    let mut total = 0;
    let p99_queue = delays.iter().position(|n| {
        total += n;
        dequeued > 0 && total >= dequeued - dequeued / 100
    });
    let summary = serde_json::json!({"epoch_us":epoch,"duration_us":start.elapsed().as_micros(),"mouse_packets":count,
        "history_peak_rows":peak_rows,"history_capacity_bytes":history.capacity()*std::mem::size_of::<Row>(),
        "gain":profile.gain,"drag_fire":profile.drag_fire,"fire_gain":profile.fire_gain,
        "main_drag_moves":drag_moves,"main_moves_from_handoff":late_main_moves,"overflow_look_starts":overflow_starts,"left_aim_samples":left_samples,
        "mapped_changes":mapped,"stream_dequeues":dequeued,"rejected_batches":rejected,
        "max_queue_us":max_queue_us,"p99_queue_us_capped_at_5000":p99_queue,
        "p99_mapper_us_capped_at_5000":p99,"transport_backlog_max":max_queue,"camera_rebases":rebases,"observed_errors":errors,
        "recorder_drops":drops,"early_evictions":evicted,"markers_us":markers,"focus_tail_us":focus_tail,"notes":"Mapper timing excludes guest and transport. Marker windows truncate at session boundaries. High queue depth suggests transport pressure. No camera angle, aim state or display latency inferred."});
    std::fs::write(
        dir.join("summary.json"),
        serde_json::to_vec_pretty(&summary)?,
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn focus_failure_keeps_one_partial_trace_separate_from_f8() {
        let profile: Profile = toml::from_str(include_str!("../stride.toml")).unwrap();
        let dir = std::env::temp_dir().join(format!("stride-focus-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let buf = Arc::new(Buffer {
            queue: ArrayQueue::new(8),
            drops: AtomicU64::new(0),
            stop: AtomicBool::new(true),
        });
        for (us, kind) in [
            (1, "raw"),
            (2, "focus_check_failed"),
            (3, "focus_check_failed"),
            (4, "release"),
        ] {
            buf.queue
                .push(Row {
                    us,
                    kind,
                    ..Row::default()
                })
                .unwrap();
        }
        write(
            buf,
            &dir,
            Instant::now(),
            0,
            &Profile {
                avd: "Stride37".into(),
                ..profile
            },
        )
        .unwrap();
        let summary = std::fs::read(dir.join("summary.json")).unwrap();
        let summary: serde_json::Value = serde_json::from_slice(&summary).unwrap();
        assert_eq!(summary["focus_tail_us"], 2);
        assert_eq!(summary["markers_us"], serde_json::json!([]));
        let clip = std::fs::read_to_string(dir.join("marker-2.csv")).unwrap();
        assert!(clip.contains("raw") && clip.contains("release"));
        assert!(!dir.join("marker-3.csv").exists());
        for name in ["summary.json", "marker-2.csv", "context.csv"] {
            std::fs::remove_file(dir.join(name)).unwrap();
        }
        std::fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn intermittent_history_reuses_storage() {
        let mut history = VecDeque::with_capacity(INITIAL_ROWS);
        let start = Instant::now();
        for burst in 0..180 {
            for i in 0..400 {
                assert!(!retain(
                    &mut history,
                    Row {
                        us: burst * 10_000_000 + i * 2_000,
                        ..Row::default()
                    }
                ));
            }
            assert!(history.len() <= 2000);
        }
        assert_eq!(history.capacity(), INITIAL_ROWS);
        println!("30 minutes of synthetic timestamps, 72000 rows in {:?}, {} bytes reserved vs {} before",
            start.elapsed(),history.capacity()*size_of::<Row>(),100_000*size_of::<Row>());
        let mut losses = 0;
        history.clear();
        for us in 0..500_000 {
            losses += usize::from(retain(
                &mut history,
                Row {
                    us,
                    ..Row::default()
                },
            ));
        }
        assert_eq!(history.len(), ROW_LIMIT);
        assert_eq!(losses, 100_000);
    }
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
