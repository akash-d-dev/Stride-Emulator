use crate::Profile;
use serde::{Deserialize, Serialize};
use std::fs;

pub const FILE: &str = "profiles/free-fire-max.toml";
pub const BINDINGS: [usize; 6] = [0, 1, 2, 3, 4, 6];

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Layout {
    anchor: [f64; 2],
    region: [f64; 2],
    stick: [f64; 2],
    radius: f64,
    fire: [f64; 2],
    scope: [f64; 2],
    gain: [f64; 2],
    #[serde(default)]
    drag_fire: bool,
    #[serde(default = "crate::input::default_fire_gain")]
    fire_gain: [f64; 2],
    keys: [u16; 6],
}
pub fn load(base: &Profile, reset: bool) -> Result<Profile, String> {
    let text = if reset || !std::path::Path::new(FILE).exists() {
        include_str!("../profiles/default-max.toml").to_string()
    } else {
        fs::read_to_string(FILE).map_err(|e| e.to_string())?
    };
    let l: Layout = toml::from_str(&text).map_err(|e| e.to_string())?;
    let mut p = base.clone();
    p.anchor = l.anchor;
    p.region = Some(l.region);
    p.gain = l.gain;
    p.drag_fire = l.drag_fire;
    p.fire_gain = l.fire_gain;
    p.radius = l.radius;
    p.stick = l.stick;
    p.points[0] = l.fire;
    p.points[2] = l.scope;
    p.keys.fill(0);
    for (j, key) in BINDINGS.into_iter().zip(l.keys) {
        p.keys[j] = key;
    }
    p.validate()?;
    Ok(p)
}
pub fn save(p: &Profile) -> Result<(), String> {
    write_profile(p, FILE)
}
fn write_profile(p: &Profile, path: &str) -> Result<(), String> {
    p.validate()?;
    let l = Layout {
        anchor: p.anchor,
        region: p.region.ok_or("Select MAX controls")?,
        gain: p.gain,
        drag_fire: p.drag_fire,
        fire_gain: p.fire_gain,
        stick: p.stick,
        radius: p.radius,
        fire: p.points[0],
        scope: p.points[2],
        keys: BINDINGS.map(|i| p.keys[i]),
    };
    let data = toml::to_string_pretty(&l).map_err(|e| e.to_string())?;
    let temp = format!("{path}.{}.tmp", std::process::id());
    fs::write(&temp, data)
        .and_then(|_| fs::rename(temp, path))
        .map_err(|e| e.to_string())
}

pub fn markers(p: &Profile) -> [[f64; 2]; 4] {
    [p.anchor, p.stick, p.points[0], p.points[2]]
}
pub fn place(p: &mut Profile, marker: usize, xy: [f64; 2]) {
    match marker {
        0 => p.anchor = [xy[0].clamp(0.56, 0.90), xy[1].clamp(0.10, 0.90)],
        1 => {
            let reach = p.radius * p.height as f64 / p.width as f64;
            p.stick = [
                xy[0].clamp(p.radius, 0.489 - reach),
                xy[1].clamp(p.radius, 1. - p.radius),
            ];
        }
        2 | 3 => {
            p.points[(marker - 2) * 2] = [
                xy[0].clamp(crate::input::LOOK_MIN_X, 0.999),
                xy[1].clamp(0.001, 0.999),
            ]
        }
        _ => (),
    }
}

pub fn resize(p: &mut Profile, marker: usize, direction: f64) {
    match marker {
        0 => {
            if let Some(region) = &mut p.region {
                for x in region {
                    *x = (*x + direction * 0.025).clamp(0.1, 0.9);
                }
            }
        }
        1 => {
            p.radius = (p.radius + direction * 0.005).clamp(0.01, 0.18);
            place(p, 1, p.stick)
        }
        _ => (),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn user_saves_do_not_copy_device_settings() {
        let mut p = load(
            &toml::from_str(include_str!("../stride.toml")).unwrap(),
            true,
        )
        .unwrap();
        let tmp = std::env::temp_dir().join(format!("stride-layout-{}.toml", std::process::id()));
        let file = tmp.to_str().unwrap();
        write_profile(&p, file).unwrap();
        place(&mut p, 2, [0.75, 0.8]);
        p.gain = [0.505, 0.405];
        p.fire_gain = [0.32, 0.4];
        p.keys.swap(4, 6);
        write_profile(&p, file).unwrap();
        let got: Layout = toml::from_str(&fs::read_to_string(file).unwrap()).unwrap();
        assert_eq!(got.fire, [0.75, 0.8]);
        assert_eq!(got.gain, p.gain);
        assert_eq!(got.fire_gain, p.fire_gain);
        assert!(got.drag_fire);
        assert_eq!(got.keys, [87, 65, 83, 68, 2, 1]);
        p.keys[6] = 2;
        assert!(write_profile(&p, file).is_err());
        assert_eq!(
            got,
            toml::from_str::<Layout>(&fs::read_to_string(file).unwrap()).unwrap()
        );
        fs::remove_file(file).unwrap()
    }
    #[test]
    fn resize_drag_and_reserved_keys() {
        let mut p = load(
            &toml::from_str(include_str!("../stride.toml")).unwrap(),
            true,
        )
        .unwrap();
        for multiplier in [-1., 1.] {
            for marker in 0..4 {
                place(&mut p, marker, [multiplier * 1.5, -multiplier]);
                for _ in 0..100 {
                    resize(&mut p, marker, multiplier);
                }
                p.validate().unwrap();
                assert!(p.limits()[0][0] > p.width / 2);
                assert!(p.stick[0] < 0.5 && p.points[0][0] > 0.5 && p.points[2][0] > 0.5);
            }
        }
        for key in [0, 2, 27, 113, 114, 119, 192] {
            p.keys[4] = key;
            assert!(p.validate().is_err())
        }
    }
}
