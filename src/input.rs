use serde::{Deserialize, Serialize};

pub const LOOK_MIN_X: f64 = 0.52;
pub fn default_fire_gain() -> [f64; 2] {
    [0.45, 0.45]
}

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
    #[serde(default)]
    pub drag_fire: bool,
    #[serde(default = "default_fire_gain")]
    pub fire_gain: [f64; 2],
    pub anchor: [f64; 2],
    #[serde(default)]
    pub region: Option<[f64; 2]>,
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
            || !self
                .gain
                .iter()
                .chain(&self.fire_gain)
                .all(|g| (0.001..=8.).contains(g))
            || (self.drag_fire && self.region.is_none())
            || !(0.01..=0.18).contains(&self.radius)
            || !self
                .stick
                .iter()
                .all(|x| (self.radius..=1. - self.radius).contains(x))
            || !self.anchor.iter().all(|x| (0.10..=0.90).contains(x))
            || self
                .region
                .is_some_and(|r| !r.iter().all(|x| (0.1..=0.9).contains(x)))
            || !self.points.iter().flatten().all(|x| (0.0..1.).contains(x))
            || self.keys.iter().enumerate().any(|(i, k)| {
                if self.region.is_some() && !crate::layout::BINDINGS.contains(&i) {
                    return *k != 0;
                }
                matches!(*k,0|3..=6|27|113|114|119|192|255..) || self.keys[..i].contains(k)
            })
        {
            return Err("Invalid display, resource, binding, AVD or touch configuration".into());
        }
        if self.region.is_some()
            && (self.anchor[0] < 0.56
                || self.stick[0] + self.radius * self.height as f64 / self.width as f64 > 0.49
                || [self.points[0], self.points[2]]
                    .iter()
                    .any(|xy| xy[0] < LOOK_MIN_X))
        {
            return Err(
                "Keep the joystick on the left and LOOK, MAIN and SCOPE on the right.".into(),
            );
        }
        Ok(())
    }
    fn pos(&self, p: [f64; 2]) -> [i32; 2] {
        [
            (p[0] * self.width as f64) as i32,
            (p[1] * self.height as f64) as i32,
        ]
    }
    pub fn limits(&self) -> [[i32; 2]; 2] {
        let center = self.pos(self.anchor);
        std::array::from_fn(|k| {
            let size = [self.width, self.height][k];
            let reach = (self.region.map_or(1., |r| r[k] * 0.5) * size as f64).round() as i32;
            let low = if self.region.is_some() && k == 0 {
                (size as f64 * LOOK_MIN_X).ceil() as i32
            } else {
                size / 20
            };
            [
                (center[k] - reach).max(low),
                (center[k] + reach).min(size - size / 20),
            ]
        })
    }
    // Bias only the axis that ran out of room. Repeated pans can use most
    // of the available rectangle, with some travel reserved for reversals.
    pub fn restart(&self, direction: [i32; 2], dragging: bool) -> [i32; 2] {
        let anchor = self.pos(self.anchor);
        if self.region.is_none() {
            return anchor;
        }
        let limits = self.limits();
        let next = std::array::from_fn(|k| {
            let [lo, hi] = limits[k];
            // Reserve extra space near the right-side fire and scope buttons.
            // Match available travel in both directions on sustained fire.
            let percent = match (k, dragging || direction[k] < 0) {
                (0, true) => 27,
                (0, false) => 16,
                _ => 32,
            };
            let pad = (hi - lo) * percent / 100;
            match direction[k].signum() {
                1 => anchor[k].min(lo + pad),
                -1 => anchor[k].max(hi - pad),
                _ => anchor[k],
            }
        });
        // A new gesture is a tap for hit testing. Stay away from mapped buttons.
        for button in [self.points[0], self.points[2]] {
            let xy = self.pos(button);
            if (xy[0] - next[0]).abs().max((xy[1] - next[1]).abs()) < self.height / 10 {
                return anchor;
            }
        }
        next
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
        let Some(j) = p.keys.iter().position(|k| *k == key && key != 0) else {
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
            if j == 4 && p.drag_fire {
                // The draggable primary button takes over from LOOK. Never
                // leave the previous camera finger competing for a drag.
                self.lift(&mut b, 0);
            }
            let slot = if p.region.is_some() {
                Some(if j == 4 { 2 } else { 3 })
            } else {
                (2..10).find(|&i| self.active[i].is_none())
            };
            if let Some(i) = slot {
                self.emit(&mut b, i, j as u8, p.pos(p.points[j - 4]), false)
            } else {
                b.failed = true
            }
        } else if let Some(i) =
            (2..10).find(|&i| self.active[i].is_some_and(|c| c.action == j as u8))
        {
            if j == 4 && p.drag_fire {
                self.lift(&mut b, 0);
            }
            self.lift(&mut b, i)
        }
        b
    }
    pub fn dragging(&self, p: &Profile) -> bool {
        p.drag_fire && self.active[2].is_some()
    }
    pub fn motion(&mut self, p: &Profile, raw: [i32; 2]) -> Batch {
        let mut b = Batch::default();
        let dragging = self.dragging(p);
        let gain = if dragging { p.fire_gain } else { p.gain };
        let mut d = [0; 2];
        for k in 0..2 {
            let v = raw[k] as f64 * gain[k] + self.residual[k];
            d[k] = (v + 0.5).floor() as i32;
            self.residual[k] = v - d[k] as f64;
        }
        if d == [0, 0] {
            return b;
        }
        let mut anchor = p.pos(p.anchor);
        // During fire, an active LOOK means it already owns the whole drag.
        // Keep MAIN pressed and stationary until the physical button comes up.
        if dragging && self.active[0].is_none() {
            let c = self.active[2].unwrap();
            let origin = p.pos(p.points[0]);
            let bounds = [
                [
                    ((p.width as f64 * LOOK_MIN_X).ceil() as i32).min(origin[0]),
                    (p.width * 98 / 100).max(origin[0]),
                ],
                [
                    (p.height / 25).min(origin[1]),
                    (p.height * 96 / 100).max(origin[1]),
                ],
            ];
            // If either axis would clip, give LOOK this entire packet. Sending
            // X and Y to different Android fingers can leave only one responsive.
            let exhausted = crossing(c, d, bounds);
            if exhausted == [0, 0] {
                self.emit(&mut b, 2, 4, [c.x + d[0], c.y + d[1]], false);
                return b;
            }
            anchor = p.restart(exhausted, true);
        }
        let limits = p.limits();
        // Avoid a clipped MOVE immediately followed by UP in the same packet.
        // Android can extrapolate that last MOVE beyond the intended endpoint.
        if let Some(c) = self.active[0].filter(|_| dragging) {
            let edge = crossing(c, d, limits);
            if edge != [0, 0] {
                anchor = p.restart(edge, true);
                self.lift(&mut b, 0);
            }
        }
        // Split large deltas along their trajectory. Never teleport a held finger.
        while d != [0, 0] && !b.failed {
            if self.active[0].is_none() {
                self.emit(&mut b, 0, 0, anchor, false)
            }
            let Some(c) = self.active[0] else { break };
            let part = segment(c, d, limits);
            if part != [0, 0] {
                self.emit(&mut b, 0, 0, [c.x + part[0], c.y + part[1]], false)
            }
            for k in 0..2 {
                d[k] -= part[k]
            }
            if d != [0, 0] {
                let at = [c.x + part[0], c.y + part[1]];
                anchor = p.restart(
                    std::array::from_fn(|k| {
                        if at[k] == limits[k][usize::from(d[k] > 0)] {
                            d[k]
                        } else {
                            0
                        }
                    }),
                    dragging,
                );
                self.lift(&mut b, 0)
            }
        }
        b
    }
}

fn crossing(c: Change, d: [i32; 2], bounds: [[i32; 2]; 2]) -> [i32; 2] {
    std::array::from_fn(|k| {
        let at = [c.x, c.y][k];
        if (bounds[k][0] - at..=bounds[k][1] - at).contains(&d[k]) {
            0
        } else {
            d[k]
        }
    })
}
fn segment(c: Change, d: [i32; 2], limits: [[i32; 2]; 2]) -> [i32; 2] {
    let mut step = 1f64;
    for (at, delta, bounds) in [(c.x, d[0], limits[0]), (c.y, d[1], limits[1])] {
        if delta != 0 {
            let edge = bounds[usize::from(delta > 0)];
            step = step.min((edge - at) as f64 / delta as f64);
        }
    }
    d.map(|v| (v as f64 * step).round() as i32)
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
    fn core_layout_independent_trajectories() {
        let mut p = crate::layout::load(&profile(), true).unwrap();
        p.drag_fire = false;
        let mut m = Engine::default();
        let mut clean = Engine::default();
        let [[left, right], [top, bottom]] = p.limits();
        for cycle in 0..1000 {
            assert_eq!(m.key(&p, 9, true).len, 0);
            assert_eq!(m.key(&p, 82, true).len, 0);
            let scope = m.key(&p, 2, true).events[0];
            assert_eq!(scope.slot, 3);
            m.key(&p, 87, true);
            let movement = m.key(&p, 68, true).events[0];
            let mut rebases = 0;
            for step in 0..50 {
                if step == 5 {
                    assert_eq!(m.key(&p, 1, true).events[0].slot, 2)
                }
                if step == 34 {
                    assert_eq!(m.key(&p, 1, false).events[0].slot, 2)
                }
                let sign = if (cycle + step / 15) % 2 == 0 { 1 } else { -1 };
                let raw = if step == 16 {
                    [1800 * sign, -2100]
                } else {
                    [sign, -1]
                };
                let b = m.motion(&p, raw);
                let other = clean.motion(&p, raw);
                assert!(!b.failed && b.len == other.len);
                assert_eq!(m.residual, clean.residual);
                for (e, ref_e) in b.events().iter().zip(other.events()) {
                    assert_eq!(
                        (e.slot, e.x, e.y, e.phase),
                        (0, ref_e.x, ref_e.y, ref_e.phase)
                    );
                    assert!((left..=right).contains(&e.x) && (top..=bottom).contains(&e.y));
                    rebases += usize::from(e.phase == "up");
                }
                assert_eq!(m.active[1].unwrap().life, movement.life);
                assert_eq!(m.active[3].unwrap().life, scope.life);
                if (5..34).contains(&step) {
                    let fire = m.active[2].unwrap();
                    assert_eq!([fire.x, fire.y], p.pos(p.points[0]));
                }
            }
            assert!(rebases > 0);
            assert_eq!(m.release().len, 3);
            assert_eq!(m.release().len, 0);
            clean.release();
        }
    }
    #[test]
    fn core_profile_polling_workloads() {
        let p = crate::layout::load(&profile(), true).unwrap();
        let mut m = Engine::default();
        for rate in [125, 250, 500, 1000, 2000, 4000, 8000] {
            let mut durations = Vec::with_capacity(rate * 10);
            let mut path = [0i64; 2];
            let mut previous = [0; 2];
            let mut counts = [0i64; 2];
            for i in 0..rate * 10 {
                let dx = if i % 101 < 78 { 3 } else { -1 };
                let dy = if i % 73 < 60 { -1 } else { 1 };
                let start = std::time::Instant::now();
                let b = std::hint::black_box(m.motion(&p, [dx, dy]));
                durations.push(start.elapsed().as_nanos());
                assert!(!b.failed);
                for e in b.events() {
                    if e.phase == "move" {
                        path[0] += (e.x - previous[0]) as i64;
                        path[1] += (e.y - previous[1]) as i64;
                    }
                    previous = [e.x, e.y];
                }
                counts[0] += dx as i64;
                counts[1] += dy as i64;
                for k in 0..2 {
                    assert!((counts[k] as f64 * p.gain[k] - path[k] as f64).abs() <= 0.500001)
                }
            }
            durations.sort_unstable();
            let ns = durations[(durations.len() * 99 / 100) - 1];
            println!(
                "{} Hz workload, {} events, p99 {} ns",
                rate,
                durations.len(),
                ns
            );
            assert!(ns < 1_000_000);
            m.release();
        }
    }
    #[test]
    fn drag_keeps_one_main_contact_and_never_moves_stick_or_scope() {
        let p = crate::layout::load(&profile(), true).unwrap();
        assert!(p.drag_fire);
        let mut m = Engine::default();
        m.key(&p, 87, true);
        m.key(&p, 2, true);
        m.motion(&p, [40, 5]);
        let start = m.key(&p, 1, true);
        assert_eq!(start.len, 2);
        assert_eq!((start.events[0].slot, start.events[0].phase), (0, "up"));
        let fire = start.events[1];
        assert_eq!((fire.slot, fire.phase), (2, "down"));
        let moves = m.motion(&p, [20, -20]);
        assert_eq!(moves.len, 1);
        assert_eq!(
            (moves.events[0].life, moves.events[0].x, moves.events[0].y),
            (fire.life, fire.x + 9, fire.y - 9)
        );
        let beyond = m.motion(&p, [-3200, -3000]);
        assert!(
            !beyond.failed
                && beyond
                    .events()
                    .iter()
                    .any(|e| e.slot == 0 && e.phase == "move")
        );
        let reverse = m.motion(&p, [10, 10]);
        assert_eq!(reverse.len, 1);
        assert_eq!(reverse.events[0].phase, "move");
        assert_eq!(reverse.events[0].slot, 0);
        let end = m.key(&p, 1, false);
        assert_eq!(end.len, 2);
        assert_eq!((end.events[1].phase, end.events[1].life), ("up", fire.life));
        assert!(!m.dragging(&p));
        assert_eq!(m.motion(&p, [0, -10]).events[0].slot, 0);
        assert_eq!(m.release().len, 3);
        assert_eq!(m.release().len, 0);
    }
    #[test]
    fn crossing_either_fire_edge_hands_the_whole_packet_to_look() {
        let p = crate::layout::load(&profile(), true).unwrap();
        for crossing in [[700, 20], [-1600, 20], [20, 900], [20, -1500], [700, 900]] {
            let mut m = Engine::default();
            let fire = m.key(&p, 1, true).events[0];
            let batch = m.motion(&p, crossing);
            assert!(!batch.failed && batch.len >= 2);
            assert!(batch.events().iter().all(|e| e.slot == 0));
            let look = m.active[0].unwrap();
            let diagonal = m.motion(&p, [20, -40]);
            assert_eq!(diagonal.len, 1);
            let e = diagonal.events[0];
            assert_eq!(
                (e.slot, e.life, e.x - look.x, e.y - look.y),
                (0, look.life, 9, -18)
            );
            let release = m.key(&p, 1, false);
            assert_eq!(release.len, 2);
            let up = release.events[1];
            assert_eq!(
                (up.phase, up.life, up.x, up.y),
                ("up", fire.life, fire.x, fire.y)
            );
            assert_eq!(m.release().len, 0);
        }
    }
    #[test]
    fn held_fire_restarts_before_a_normal_packet_would_clip() {
        let p = crate::layout::load(&profile(), true).unwrap();
        let mut m = Engine::default();
        m.key(&p, 1, true);
        let mut restarts = 0;
        for i in 0..1200 {
            let b = m.motion(
                &p,
                [
                    if i < 600 { 80 } else { -80 },
                    if i % 120 < 60 { 2 } else { -2 },
                ],
            );
            assert!(!b.failed);
            assert_eq!(b.events().iter().filter(|e| e.phase == "move").count(), 1);
            if b.len == 3 {
                let [up, down, moved] = b.events()[..] else {
                    unreachable!()
                };
                assert_eq!((up.phase, down.phase, moved.phase), ("up", "down", "move"));
                assert_eq!(moved.life, down.life);
                assert_ne!(up.life, down.life);
                assert_eq!((moved.x - down.x).abs(), 36);
                restarts += 1;
            }
        }
        assert!(restarts >= 60);
        assert_eq!(m.release().len, 2);
        assert!(m.active.iter().all(Option::is_none));
    }
    #[test]
    fn edge_reversals_keep_one_camera_touch_until_fire_release() {
        let p = crate::layout::load(&profile(), true).unwrap();
        let mut m = Engine::default();
        m.key(&p, 1, true);
        m.motion(&p, [700, 0]);
        let life = m.active[0].unwrap().life;
        for i in 0..1000 {
            let v = if i % 2 == 0 { -1 } else { 1 };
            let b = m.motion(&p, [4 * v, 3 * v]);
            assert_eq!(b.len, 1);
            assert_eq!((b.events[0].phase, b.events[0].slot), ("move", 0));
            assert_eq!(m.active[0].unwrap().life, life);
        }
        assert_eq!(m.key(&p, 1, false).len, 2);
        m.key(&p, 1, true);
        assert_eq!(m.motion(&p, [-10, 0]).events[0].slot, 2);
        assert!(m.active[0].is_none());
    }
    #[test]
    fn long_pans_conserve_travel_and_reduce_restarts() {
        let p = crate::layout::load(&profile(), true).unwrap();
        for fire in [false, true] {
            for direction in [-1, 1] {
                let mut m = Engine::default();
                let mut last = [0; 3];
                if fire {
                    last[2] = m.key(&p, 1, true).events[0].x;
                }
                let mut distance = 0;
                let mut lifts = 0;
                for _ in 0..2000 {
                    let b = m.motion(&p, [10 * direction, 0]);
                    assert!(!b.failed);
                    for e in b.events() {
                        assert!(e.x >= p.limits()[0][0]);
                        let prev = &mut last[e.slot as usize];
                        if e.phase == "move" {
                            distance += e.x - *prev;
                        }
                        if e.phase == "up" {
                            assert_eq!(e.slot, 0);
                            lifts += 1;
                        }
                        *prev = e.x;
                    }
                }
                assert_eq!(distance, 9000 * direction);
                eprintln!("pan fire={fire} sign={direction} lifts={lifts}");
                assert!((12..=16).contains(&lifts));
            }
        }
    }
    #[test]
    fn million_drag_and_look_deltas_are_conserved() {
        let p = crate::layout::load(&profile(), true).unwrap();
        let mut m = Engine::default();
        let mut seed = 17u32;
        let mut goal = [0.; 2];
        let mut sent = [0i64; 2];
        let mut durations = Vec::with_capacity(1_000_000);
        let mut overflow = 0;
        for i in 0..1_000_000 {
            if i % 2000 == 0 {
                m.key(&p, 87, true);
                m.key(&p, 2, true);
            }
            if i % 1000 == 0 {
                m.key(&p, 1, i % 2000 == 0);
            }
            let raw = [0; 2].map(|_| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                ((seed >> 16) as i32 % 301) - 150
            });
            let mut last = m.active;
            let gain = if m.dragging(&p) { p.fire_gain } else { p.gain };
            let start = std::time::Instant::now();
            let batch = std::hint::black_box(m.motion(&p, raw));
            durations.push(start.elapsed().as_nanos());
            assert!(!batch.failed);
            if m.dragging(&p) && m.active[0].is_some() {
                assert!(batch.events().iter().all(|e| e.slot == 0));
            }
            for e in batch.events() {
                assert!(matches!(e.slot, 0 | 2));
                assert!(e.x >= p.width / 2 && e.x < p.width && e.y > 0 && e.y < p.height);
                if e.slot == 2 {
                    assert_eq!(e.phase, "move")
                }
                if e.slot == 0 && m.dragging(&p) {
                    overflow += 1;
                }
                let prior = &mut last[e.slot as usize];
                if e.phase == "move" {
                    let old = prior.unwrap();
                    assert_eq!(old.life, e.life);
                    sent[0] += (e.x - old.x) as i64;
                    sent[1] += (e.y - old.y) as i64;
                }
                *prior = (e.phase != "up").then_some(*e);
            }
            for k in 0..2 {
                goal[k] += gain[k] * raw[k] as f64;
                assert!((goal[k] - sent[k] as f64).abs() <= 0.50001);
            }
            assert!(m.active[1].unwrap().x < p.width / 2);
            assert!(m.active[3].is_some());
        }
        assert!(overflow > 0);
        durations.sort_unstable();
        println!(
            "1M alternating drag / look p99 {} ns, fixed engine {} B, batch {} B",
            durations[989999],
            size_of::<Engine>(),
            size_of::<Batch>()
        );
        assert!(durations[989999] < 1_000_000);
        m.release();
        assert!(m.active.iter().all(Option::is_none));
    }
    #[test]
    fn overload_is_explicit() {
        let mut m = Engine::default();
        assert!(m.motion(&profile(), [i32::MAX, 0]).failed);
    }
}
