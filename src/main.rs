mod desktop;
mod input;
mod layout;
mod metrics;
mod record;
mod session;
mod transport;

use input::Profile;
use std::{path::Path, time::Duration};
mod backend;
use backend::lab_active;
fn lab_check(p: Profile) -> Result<(), String> {
    if !backend::available() || !lab_active(&p) {
        return Err("Expected foreground Stride Lab with configured size".into());
    }
    backend::configure_lab(&p)?;
    let (_, link) = backend::connect(None)?;
    for _ in 0..100 {
        if link.connected() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50))
    }
    if !link.connected() || !lab_active(&p) {
        return Err("Lab focus or authenticated session unavailable".into());
    }
    let mut engine = input::Engine::default();
    let batches = [
        engine.motion(&p, [100, 100]),
        engine.key(&p, 87, true),
        engine.key(&p, 1, true),
        engine.motion(&p, [-70, 52]),
        engine.key(&p, 1, false),
        engine.release(),
    ];
    for b in batches {
        for &e in b.events() {
            link.send
                .try_send((e, 0, std::time::Instant::now()))
                .map_err(|_| "Stream closed")?;
            std::thread::sleep(Duration::from_millis(24));
        }
    }
    link.close();
    println!("Lab sequence sent. Verify Android MotionEvents independently.");
    Ok(())
}
#[derive(PartialEq)]
enum Exercise {
    Short,
    Drag,
    Rotation,
    Trail,
    Soak,
}

/// End-to-end exercise for our own activity only. It never launches a game.
fn verify_lab(mut p: Profile, exercise: Exercise) -> Result<(), String> {
    let soak = exercise == Exercise::Soak;
    let trail = exercise == Exercise::Trail;
    let rotation = exercise == Exercise::Rotation;
    let drag = rotation || exercise == Exercise::Drag;
    // Preserve the previous fixed-button comparison as a separate control.
    if p.region.is_some() {
        p.drag_fire = drag;
    }
    if !backend::available() || !lab_active(&p) {
        return Err("Start the Stride lab first".into());
    }
    let mut play = session::Play::open(p.clone())?;
    println!("{}", play.log.dir.display());
    let settings = if rotation {
        "One sustained fire hold with long horizontal pans, small vertical corrections, movement and scope."
    } else if drag {
        "Manual drag mapping exercise. MAIN takes over from LOOK, reaches an edge and reverses."
    } else if soak {
        "30 minutes of periodic four-contact lab gestures."
    } else if trail {
        "One continuous camera gesture beyond the trail capacity with stationary button transitions."
    } else {
        "Short lab gestures. The marker window is intentionally partial."
    };
    std::fs::write(
        play.log.dir.join("session.json"),
        serde_json::json!({"scene":"Stride Input Lab · transport check","settings":settings})
            .to_string(),
    )
    .map_err(|e| e.to_string())?;
    std::thread::sleep(Duration::from_secs(3));
    if !play.ready() || !lab_active(&p) {
        return Err("Lab disconnected".into());
    }
    play.log.mark("capture");
    let [forward, _, _, _, primary, ..] = p.keys;
    let started = std::time::Instant::now();
    let passes = if soak {
        180
    } else if trail || rotation {
        1
    } else {
        4
    };
    for pass in 0..passes {
        if soak {
            std::thread::sleep(Duration::from_secs(pass * 10).saturating_sub(started.elapsed()));
        }
        if !lab_active(&p) || !play.focused() {
            return Err("Lab lost focus".into());
        }
        if !play.key(forward, true) || (p.region.is_none() && !play.key(primary, true)) {
            return Err("Contact failed".into());
        }
        std::thread::sleep(Duration::from_millis(40));
        if trail || rotation || pass == if soak { 4 } else { 1 } {
            play.log.mark("marker")
        }
        let steps = if rotation {
            1200
        } else if trail {
            1440
        } else {
            120
        };
        for step in 0..steps {
            if !play.focused() {
                return Err("Lab focus expired".into());
            }
            let sign = if step % 120 < 60 { 1 } else { -1 };
            let (flags, delta) = if rotation {
                // 21,600 px out and back. Y alone stays inside the fire area.
                // Keep the same joystick and MAIN for the entire excursion.
                if matches!(step, 150 | 450 | 750 | 1050)
                    && !play.key(p.keys[3], matches!(step, 150 | 750))
                {
                    return Err("Joystick transition failed".into());
                }
                let flags = match step {
                    0 => 1,
                    300 => 4,
                    900 => 8,
                    _ => 0,
                };
                (flags, [if step < 600 { 80 } else { -80 }, 2 * sign])
            } else if trail {
                // Both buttons share a stationary report in each direction.
                // Opposite steps cancel exactly, including the stationary pair.
                match step {
                    20 => (1 | 4, [0, 0]),
                    1400 => (2 | 8, [0, 0]),
                    _ => (0, [8 * sign, -6 * sign]),
                }
            } else if p.region.is_some() {
                // Exercise the Windows mouse packet decoder with bundled
                // MAX bindings, without generating any desktop input.
                let flags = match step {
                    5 => 1,
                    10 => 4,
                    95 => 8,
                    115 if drag => 2,
                    108 if !drag => 2,
                    _ => 0,
                };
                let delta = if drag {
                    [46 * sign, -38 * sign]
                } else {
                    [28 * sign, -23 * sign]
                };
                (flags, delta)
            } else {
                (0, [6 * sign, 4 * sign])
            };
            if !play.mouse_packet(flags, delta[0], delta[1]) {
                return Err("Motion failed".into());
            }
            std::thread::sleep(Duration::from_millis(5))
        }
        if rotation && !play.key(primary, false) {
            return Err("Fire release failed".into());
        }
        play.release();
        std::thread::sleep(Duration::from_millis(100))
    }
    if soak {
        std::thread::sleep(Duration::from_secs(1800).saturating_sub(started.elapsed()));
    }
    if !play.ready() || !play.focused() {
        return Err("Stream lost".into());
    }
    drop(play);
    Ok(())
}
fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("check-max") => {
            let p=layout::load(&Profile::read()?,false)?;
            let Some(target @ backend::Surface::Max(_))=backend::surface() else {
                return Err("Stride37 not detected.".into())
            };
            if !backend::active(&p,target) {
                return Err("Controls inactive. Check the foreground game and display dimensions.".into())
            }
            println!("Stride37 and Free Fire MAX foreground verified at {}x{}. No touches sent.",p.width,p.height);
            Ok(())
        }
        Some("analyze") => {
            let file = args.get(2).ok_or("Expected a PresentMon CSV")?;
            let report = metrics::analyze(Path::new(file)).map_err(|e| e.to_string())?;
            println!("{}", serde_json::to_string_pretty(&report).unwrap());
            Ok(())
        }
        Some("verify-lab") => verify_lab(Profile::read()?, Exercise::Short),
        Some("verify-core") => verify_lab(layout::load(&Profile::read()?, true)?, Exercise::Short),
        Some("verify-drag") => verify_lab(layout::load(&Profile::read()?, true)?, Exercise::Drag),
        Some("verify-rotation") => verify_lab(layout::load(&Profile::read()?,true)?,Exercise::Rotation),
        Some("verify-trail") => verify_lab(layout::load(&Profile::read()?, true)?, Exercise::Trail),
        Some("soak-core") => verify_lab(layout::load(&Profile::read()?, true)?, Exercise::Soak),
        Some("lab-check") => lab_check(Profile::read()?),
        None => desktop::run(Profile::read()?),
        _ => Err(
            "Use stride [analyze <frames.csv> | check-max | lab-check | verify-lab | verify-core | verify-drag | verify-rotation | verify-trail | soak-core]"
                .into(),
        ),
    }
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}
