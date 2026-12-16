use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub sdk: String,
    pub avd: String,
    pub width: i32,
    pub height: i32,
    pub cores: u32,
    pub memory_mb: u32,
    pub fps: u32,
    pub gain: [f64; 2],
    pub anchor: [f64; 2],
    pub stick: [f64; 2],
    pub radius: f64,
    pub points: [[f64; 2]; 10],
    pub keys: [u16; 14],
}
impl Profile {
    pub fn read() -> Result<Self, String> {
        let s = std::fs::read_to_string("stride.toml").map_err(|e| e.to_string())?;
        let p: Self = toml::from_str(&s).map_err(|e| e.to_string())?;
        p.validate()?;
        Ok(p)
    }
    pub fn validate(&self) -> Result<(), String> {
        if !(640..=4096).contains(&self.width)
            || !(360..=2160).contains(&self.height)
            || self.height >= self.width
            || !(1..=12).contains(&self.cores)
            || !(2048..=8192).contains(&self.memory_mb)
            || ![60, 90, 120, 144, 180, 240].contains(&self.fps)
            || self.avd != "Stride"
            || !self.gain.iter().all(|g| (0.001..=8.).contains(g))
            || !(0.01..=0.18).contains(&self.radius)
            || !self
                .stick
                .iter()
                .all(|x| (self.radius..=1. - self.radius).contains(x))
            || !self.anchor.iter().all(|x| (0.2..=0.8).contains(x))
            || !self.points.iter().flatten().all(|x| (0.0..1.).contains(x))
            || self.keys.iter().enumerate().any(|(i, k)| {
                matches!(*k,0|3..=6|27|113|119|192|255..) || self.keys[..i].contains(k)
            })
        {
            return Err("Invalid display, resource, binding, AVD or touch configuration".into());
        }
        Ok(())
    }
    fn pos(&self, p: [f64; 2]) -> [i32; 2] {
        [
            (p[0] * self.width as f64) as i32,
            (p[1] * self.height as f64) as i32,
        ]
    }
}

#[derive(Default, Debug, Clone, Copy, Serialize)]
pub struct Change {
    pub slot: u8,
    pub life: u64,
    pub action: u8,
    pub x: i32,
    pub y: i32,
    pub phase: &'static str,
}
#[derive(Default, Clone, Copy, Debug)]
pub struct Batch {
    pub events: [Change; 32],
    pub len: usize,
    pub failed: bool,
}
impl Batch {
    pub fn events(&self) -> &[Change] {
        &self.events[..self.len]
    }
}
#[derive(Default)]
pub struct Engine {
    active: [Option<Change>; 10],
    held: [bool; 14],
    serial: u64,
    pub residual: [f64; 2],
}
impl Engine {
    fn emit(&mut self, b: &mut Batch, i: usize, action: u8, p: [i32; 2], release: bool) {
        if b.len == b.events.len() {
            b.failed = true;
            return;
        }
        let (life, phase) = match self.active[i] {
            Some(old) => (old.life, if release { "up" } else { "move" }),
            None => {
                self.serial += 1;
                (self.serial, "down")
            }
        };
        let e = Change {
            slot: i as u8,
            life,
            action,
            x: p[0],
            y: p[1],
            phase,
        };
        self.active[i] = (!release).then_some(e);
        b.events[b.len] = e;
        b.len += 1;
    }
    fn lift(&mut self, b: &mut Batch, i: usize) {
        if let Some(c) = self.active[i] {
            self.emit(b, i, c.action, [c.x, c.y], true)
        }
    }
    pub fn release(&mut self) -> Batch {
        let mut b = Batch::default();
        for i in 0..10 {
            self.lift(&mut b, i)
        }
        self.held.fill(false);
        self.residual.fill(0.);
        b
    }
    pub fn key(&mut self, p: &Profile, key: u16, down: bool) -> Batch {
        let mut b = Batch::default();
        let Some(j) = p.keys.iter().position(|k| *k == key) else {
            return b;
        };
        if self.held[j] == down {
            return b;
        }
        self.held[j] = down;
        if j < 4 {
            let x = self.held[3] as i32 - self.held[1] as i32;
            let y = self.held[2] as i32 - self.held[0] as i32;
            if x == 0 && y == 0 {
                self.lift(&mut b, 1)
            } else {
                let mut pos = p.pos(p.stick);
                if self.active[1].is_none() {
                    self.emit(&mut b, 1, 1, pos, false)
                }
                let r = p.radius * p.height as f64 / ((x * x + y * y) as f64).sqrt();
                pos[0] += (x as f64 * r).round() as i32;
                pos[1] += (y as f64 * r).round() as i32;
                self.emit(&mut b, 1, 1, pos, false);
            }
        } else if down {
            if let Some(i) = (2..10).find(|&i| self.active[i].is_none()) {
                self.emit(&mut b, i, j as u8, p.pos(p.points[j - 4]), false)
            } else {
                b.failed = true
            }
        } else if let Some(i) =
            (2..10).find(|&i| self.active[i].is_some_and(|c| c.action == j as u8))
        {
            self.lift(&mut b, i)
        }
        b
    }
    pub fn motion(&mut self, p: &Profile, raw: [i32; 2]) -> Batch {
        let mut b = Batch::default();
        let mut d = [0; 2];
        for k in 0..2 {
            let v = raw[k] as f64 * p.gain[k] + self.residual[k];
            d[k] = (v + 0.5).floor() as i32;
            self.residual[k] = v - d[k] as f64;
        }
        let anchor = p.pos(p.anchor);
        // Split large deltas along their trajectory. Never teleport a held finger.
        while d != [0, 0] && !b.failed {
            if self.active[0].is_none() {
                self.emit(&mut b, 0, 0, anchor, false)
            }
            let Some(c) = self.active[0] else { break };
            let mut step = 1f64;
            for (at, delta, size) in [(c.x, d[0], p.width), (c.y, d[1], p.height)] {
                let edge = if delta > 0 {
                    size - size / 20
                } else {
                    size / 20
                };
                if delta != 0 {
                    step = step.min((edge - at) as f64 / delta as f64)
                }
            }
            let part = d.map(|v| (v as f64 * step).round() as i32);
            if part != [0, 0] {
                self.emit(&mut b, 0, 0, [c.x + part[0], c.y + part[1]], false)
            }
            for k in 0..2 {
                d[k] -= part[k]
            }
            if d != [0, 0] {
                self.lift(&mut b, 0)
            }
        }
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn profile() -> Profile {
        toml::from_str(include_str!("../stride.toml")).unwrap()
    }
    #[test]
    fn million() {
        let p = profile();
        p.validate().unwrap();
        let mut m = Engine::default();
        let mut seed = 7u32;
        let mut total = [0i64; 2];
        let mut out = [0i64; 2];
        let mut last = [0; 2];
        for _ in 0..1_000_000 {
            let raw = [0; 2].map(|_| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                (seed % 101) as i32 - 50
            });
            let batch = m.motion(&p, raw);
            assert!(!batch.failed);
            for e in batch.events() {
                assert!((0..p.width).contains(&e.x) && (0..p.height).contains(&e.y));
                if e.phase == "move" {
                    out[0] += (e.x - last[0]) as i64;
                    out[1] += (e.y - last[1]) as i64
                }
                last = [e.x, e.y]
            }
            for k in 0..2 {
                total[k] += raw[k] as i64;
                assert!((total[k] as f64 * p.gain[k] - out[k] as f64).abs() < 0.500001)
            }
        }
    }
    #[test]
    fn simultaneous() {
        let p = profile();
        let mut m = Engine::default();
        let mut last = 0;
        for _ in 0..10000 {
            m.key(&p, 87, true);
            m.key(&p, 68, true);
            let fire = m.key(&p, 1, true).events[0];
            assert!(fire.life > last);
            last = fire.life;
            assert_eq!(m.key(&p, 1, true).len, 0);
            m.key(&p, 9, true);
            let turn = m.motion(&p, [5000, -4000]);
            assert!(turn.len > 3 && !turn.failed);
            assert!(turn.events().iter().all(|e| e.slot == 0));
            assert_eq!(m.key(&p, 1, false).events[0].life, fire.life);
            assert_eq!(m.release().len, 3);
            assert_eq!(m.release().len, 0);
            assert!(m.active.iter().all(Option::is_none));
        }
    }
    #[test]
    fn overload_is_explicit() {
        let mut m = Engine::default();
        assert!(m.motion(&profile(), [i32::MAX, 0]).failed);
    }
}
