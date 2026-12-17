use crate::{
    backend::{self, script},
    input::{Batch, Change, Engine, Profile},
    record::{Recorder, Row},
    transport::Link,
};
use std::{process::Child, time::Instant};
use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc, Arc,
    },
    time::Duration,
};
pub struct Play {
    pub target: backend::Surface,
    pub profile: Profile,
    pub pid: u32,
    pub log: Recorder,
    pub engine: Engine,
    pub link: Option<Link>,
    monitor: Option<Child>,
    sequence: u64,
    sent: [Option<Change>; 10],
    focus: Arc<AtomicU64>,
    stop_watch: mpsc::Sender<()>,
}
impl Play {
    /// The scripted tests cannot choose another app or virtual device.
    pub fn open(profile: Profile) -> Result<Self, String> {
        let Some(target @ backend::Surface::Lab(_)) = backend::surface() else {
            return Err("Replay requires the dedicated Input Lab.".into());
        };
        backend::configure_lab(&profile)?;
        Self::begin(profile, target)
    }
    pub fn manual(profile: Profile, target: backend::Surface) -> Result<Self, String> {
        if !target.is_max() {
            return Self::open(profile);
        }
        profile.validate()?;
        Self::begin(profile, target)
    }
    fn begin(profile: Profile, target: backend::Surface) -> Result<Self, String> {
        if !backend::active(&profile, target) {
            return Err("Check the foreground Android app and resolution.".into());
        }
        let mut recorded = profile.clone();
        if target.is_max() {
            recorded.avd = "Stride37".into()
        }
        let log = Recorder::open(&recorded).map_err(|e| e.to_string())?;
        if target.is_max() {
            let info = serde_json::json!({"scene":"Free Fire MAX · Stride37 · manual controls","settings":"Physical input only. Frame timings and host mappings are observed. Guest contacts, aim state and camera rotation are unavailable."});
            std::fs::write(log.dir.join("session.json"), info.to_string())
                .map_err(|e| e.to_string())?;
        }
        let pid = target.pid();
        let link = backend::manual_link(target, log.trace())?;
        let focus = Arc::new(AtomicU64::new(log.now()));
        let observed = focus.clone();
        let start = log.start;
        let (stop_watch, stop) = mpsc::channel();
        let check = profile.clone();
        std::thread::spawn(move || {
            while matches!(
                stop.recv_timeout(Duration::from_millis(if target.is_max() {
                    200
                } else {
                    400
                })),
                Err(mpsc::RecvTimeoutError::Timeout)
            ) {
                if !backend::active(&check, target) {
                    observed.store(u64::MAX, Ordering::Release);
                    break;
                }
                observed.store(start.elapsed().as_micros() as u64, Ordering::Release);
            }
        });
        let monitor = script("monitor")
            .arg("-TargetId")
            .arg(pid.to_string())
            .arg("-Directory")
            .arg(&log.dir)
            .arg("-ControllerId")
            .arg(std::process::id().to_string())
            .args([
                "-Seconds",
                "14400",
                if target.is_max() { "-Surface" } else { "-Lab" },
            ])
            .spawn()
            .ok();
        if monitor.is_none() {
            log.mark("monitor_failed")
        }

        Ok(Self {
            target,
            profile,
            pid,
            log,
            engine: Engine::default(),
            link: Some(link),
            monitor,
            sequence: 0,
            sent: [None; 10],
            focus,
            stop_watch,
        })
    }
    pub fn ready(&self) -> bool {
        self.link.as_ref().is_some_and(Link::connected)
    }
    pub fn focused(&self) -> bool {
        let latest = self.focus.load(Ordering::Acquire);
        latest != u64::MAX
            && self.log.now().saturating_sub(latest)
                < if self.target.is_max() {
                    1_000_000
                } else {
                    2_000_000
                }
    }
    pub fn send(&mut self, mut row: Row, b: Batch) -> bool {
        if row.kind != "release" && !self.focused() {
            self.log.mark("focus_check_failed");
            return false;
        }
        let Some(link) = &self.link else { return false };
        self.sequence += 1;
        row.seq = self.sequence;
        row.queued = (link.send.max_capacity() - link.send.capacity()) as u32;
        // Reserve room for emergency contact releases before forwarding a batch.
        let ok = link.connected()
            && !b.failed
            && (row.kind == "release" || link.send.capacity() >= b.len + 10);
        self.log.batch(row, &b);
        if !ok {
            self.log.mark(if row.kind == "release" {
                "release_failed"
            } else if !link.connected() {
                "disconnect"
            } else {
                "overflow"
            });
            return false;
        }
        for c in b.events() {
            if link.send.try_send((*c, row.seq, Instant::now())).is_err() {
                self.log.mark(if row.kind == "release" {
                    "release_failed"
                } else {
                    "disconnect"
                });
                return false;
            }
            self.sent[c.slot as usize] = (c.phase != "up").then_some(*c);
        }
        true
    }
    // Process every button transition, including packets with no motion.
    pub fn mouse_packet(&mut self, flags: u16, dx: i32, dy: i32) -> bool {
        for (bit, key, down) in [(1, 1, true), (2, 1, false), (4, 2, true), (8, 2, false)] {
            if flags & bit != 0 && !self.key(key, down) {
                return false;
            }
        }
        let us = self.log.now();
        let t = Instant::now();
        let dragging = self.engine.dragging(&self.profile);
        let b = self.engine.motion(&self.profile, [dx, dy]);
        let [rx, ry] = self.engine.residual;
        self.send(
            Row {
                us,
                kind: "raw",
                action: if dragging { 4 } else { 0 },
                dx,
                dy,
                rx,
                ry,
                processing_ns: t.elapsed().as_nanos() as u64,
                ..Row::default()
            },
            b,
        )
    }
    pub fn key(&mut self, k: u16, down: bool) -> bool {
        let us = self.log.now();
        let t = Instant::now();
        let b = self.engine.key(&self.profile, k, down);
        b.len == 0 && !b.failed
            || self.send(
                Row {
                    us,
                    kind: "binding",
                    processing_ns: t.elapsed().as_nanos() as u64,
                    ..Row::default()
                },
                b,
            )
    }
    pub fn release(&mut self) {
        self.engine.release();
        // An overflow can reject an UP after the mapper has already forgotten
        // its finger. Release what actually entered the stream queue.
        let b = lift_queued(&self.sent);
        self.send(
            Row {
                us: self.log.now(),
                kind: "release",
                ..Row::default()
            },
            b,
        );
    }
}
fn lift_queued(sent: &[Option<Change>; 10]) -> Batch {
    let mut b = Batch::default();
    for &c in sent.iter().flatten() {
        b.events[b.len] = Change { phase: "up", ..c };
        b.len += 1;
    }
    b
}
#[test]
fn recovery_uses_last_accepted_contact() {
    let mut sent = [None; 10];
    sent[2] = Some(Change {
        slot: 2,
        life: 19,
        phase: "down",
        x: 75,
        y: 52,
        ..Default::default()
    });
    let b = lift_queued(&sent);
    assert_eq!(b.len, 1);
    let c = b.events[0];
    assert_eq!((c.phase, c.life, c.slot, c.x, c.y), ("up", 19, 2, 75, 52));
}
impl Drop for Play {
    fn drop(&mut self) {
        let _ = self.stop_watch.send(());
        self.release();
        if let Some(link) = self.link.take() {
            if !link.close() {
                self.log.mark("stream_incomplete")
            }
        }
        let _ = std::fs::write(self.log.dir.join("stop"), "");
        if let Some(mut m) = self.monitor.take() {
            std::thread::spawn(move || {
                let _ = m.wait();
            });
        }
    }
}
