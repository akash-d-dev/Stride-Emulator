use crate::{
    backend::{self, script},
    input::{Batch, Engine, Profile},
    record::{Recorder, Row},
    transport::Link,
};
use std::{process::Child, time::Instant};
pub struct Play {
    pub profile: Profile,
    pub pid: u32,
    pub log: Recorder,
    pub engine: Engine,
    pub link: Option<Link>,
    monitor: Option<Child>,
}
impl Play {
    pub fn open(profile: Profile) -> Result<Self, String> {
        let (pid, link) = backend::connect()?;
        let log = Recorder::open(&profile).map_err(|e| e.to_string())?;
        let monitor = script("monitor")
            .arg("-TargetId")
            .arg(pid.to_string())
            .arg("-Directory")
            .arg(&log.dir)
            .args(["-Seconds", "14400", "-Lab"])
            .spawn()
            .ok();

        Ok(Self {
            profile,
            pid,
            log,
            engine: Engine::default(),
            link: Some(link),
            monitor,
        })
    }
    pub fn ready(&self) -> bool {
        self.link.as_ref().is_some_and(Link::connected)
    }
    pub fn send(&mut self, mut row: Row, b: Batch) -> bool {
        let Some(link) = &self.link else { return false };
        row.queued = (link.send.max_capacity() - link.send.capacity()) as u32;
        // Reserve room for emergency contact releases before forwarding a batch.
        let ok = link.connected()
            && !b.failed
            && (row.kind == "release" || link.send.capacity() >= b.len + 10);
        self.log.batch(row, &b);
        if !ok {
            self.log.mark("overflow");
            return false;
        }
        for c in b.events() {
            if link.send.try_send(*c).is_err() {
                self.log.mark("disconnect");
                return false;
            }
        }
        true
    }
    pub fn mouse(&mut self, dx: i32, dy: i32) -> bool {
        let us = self.log.now();
        let t = Instant::now();
        let b = self.engine.motion(&self.profile, [dx, dy]);
        let [rx, ry] = self.engine.residual;
        self.send(
            Row {
                us,
                kind: "raw",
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
        let b = self.engine.key(&self.profile, k, down);
        b.len == 0 && !b.failed
            || self.send(
                Row {
                    us: self.log.now(),
                    kind: "binding",
                    ..Row::default()
                },
                b,
            )
    }
    pub fn release(&mut self) {
        let b = self.engine.release();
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
impl Drop for Play {
    fn drop(&mut self) {
        self.release();
        if let Some(link) = self.link.take() {
            link.close()
        }
        let _ = std::fs::write(self.log.dir.join("stop"), "");
        if let Some(mut m) = self.monitor.take() {
            std::thread::spawn(move || {
                let _ = m.wait();
            });
        }
    }
}
