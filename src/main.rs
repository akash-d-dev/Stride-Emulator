mod desktop;
mod input;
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
    let (_, link) = backend::connect()?;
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
            link.send.try_send(e).map_err(|_| "Stream closed")?;
            std::thread::sleep(Duration::from_millis(24));
        }
    }
    link.close();
    println!("Lab sequence sent. Verify Android MotionEvents independently.");
    Ok(())
}
/// End-to-end exercise for our own activity only. It never launches a game.
fn verify_lab(p: Profile) -> Result<(), String> {
    if !backend::available() || !lab_active(&p) {
        return Err("Start the Stride lab first".into());
    }
    let mut play = session::Play::open(p.clone())?;
    println!("{}", play.log.dir.display());
    std::fs::write(play.log.dir.join("session.json"),r#"{"scene":"Stride Input Lab · transport check","settings":"Synthetic lab gestures. Marker window intentionally shorter than 40 seconds."}"#).map_err(|e|e.to_string())?;
    std::thread::sleep(Duration::from_secs(3));
    if !play.ready() || !lab_active(&p) {
        return Err("Lab disconnected".into());
    }
    play.log.mark("capture");
    let [forward, _, _, _, primary, ..] = p.keys;
    for pass in 0..4 {
        if !lab_active(&p) {
            return Err("Lab lost focus".into());
        }
        if !play.key(forward, true) || !play.key(primary, true) {
            return Err("Contact failed".into());
        }
        std::thread::sleep(Duration::from_millis(40));
        if pass == 1 {
            play.log.mark("marker")
        }
        for step in 0..120 {
            let sign = if step < 60 { 1 } else { -1 };
            if !play.mouse(6 * sign, 4 * sign) {
                return Err("Motion failed".into());
            }
            std::thread::sleep(Duration::from_millis(5))
        }
        play.release();
        std::thread::sleep(Duration::from_millis(100))
    }
    if !play.ready() {
        return Err("Stream lost".into());
    }
    drop(play);
    Ok(())
}
fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("analyze") => {
            let file = args.get(2).ok_or("Expected a PresentMon CSV")?;
            let report = metrics::analyze(Path::new(file)).map_err(|e| e.to_string())?;
            println!("{}", serde_json::to_string_pretty(&report).unwrap());
            Ok(())
        }
        Some("verify-lab") => verify_lab(Profile::read()?),
        Some("lab-check") => lab_check(Profile::read()?),
        None => desktop::run(Profile::read()?),
        _ => Err("Use stride [analyze <frames.csv> | lab-check | verify-lab]".into()),
    }
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}
