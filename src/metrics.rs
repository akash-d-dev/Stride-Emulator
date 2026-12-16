use serde::Serialize;
use std::{collections::BTreeMap, path::Path};
#[derive(Serialize, Debug)]
pub struct Stats {
    pub samples: usize,
    pub excluded: usize,
    pub avg_fps: f64,
    pub low1: f64,
    pub low01: f64,
    pub p99_ms: f64,
    pub p999_ms: f64,
    pub max_ms: f64,
    pub over_ms_16_67_25_33_33_50_100: [usize; 5],
}
pub fn stats(mut v: Vec<f64>, excluded: usize) -> Stats {
    v.sort_unstable_by(f64::total_cmp);
    let n = v.len();
    let low = |d: usize| {
        let k = n.div_ceil(d);
        1000. * k as f64 / v[n - k..].iter().sum::<f64>()
    };
    Stats {
        samples: n,
        excluded,
        avg_fps: low(1),
        low1: low(100),
        low01: low(1000),
        p99_ms: v[n - n / 100 - 1],
        p999_ms: v[n - n / 1000 - 1],
        max_ms: v[n - 1],
        over_ms_16_67_25_33_33_50_100: [16.67, 25., 33.33, 50., 100.]
            .map(|x| n - v.partition_point(|a| *a <= x)),
    }
}
pub fn analyze(file: &Path) -> Result<BTreeMap<String, Stats>, Box<dyn std::error::Error>> {
    let mut rdr = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(file)?;
    let h = rdr.headers()?.clone();
    let col = |name: &str| h.iter().position(|v| v.eq_ignore_ascii_case(name));
    let ids = ["Application", "ProcessID", "SwapChainAddress", "Runtime"].map(col);
    let cols = [
        "msBetweenPresents",
        "msBetweenDisplayChange",
        "DisplayedTime",
        "FrameTime",
    ]
    .map(col);
    let mut sets = BTreeMap::<String, (Vec<f64>, usize)>::new();
    for row in rdr.records() {
        let r = row?;
        let key = ids
            .iter()
            .flatten()
            .map(|i| &r[*i])
            .collect::<Vec<_>>()
            .join(" / ");
        for &i in cols.iter().flatten() {
            let (v, bad) = sets.entry(format!("{} / {}", key, &h[i])).or_default();
            match r[i].parse::<f64>() {
                Ok(x) if x > 0. && x.is_finite() => v.push(x),
                _ => *bad += 1,
            }
        }
    }
    let result: BTreeMap<_, _> = sets
        .into_iter()
        .filter(|(_, s)| !s.0.is_empty())
        .map(|(k, (v, b))| (k, stats(v, b)))
        .collect();
    if result.is_empty() {
        return Err("No valid presentation timing columns".into());
    }
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tail() {
        let mut v = vec![10.; 198];
        v.extend([40., 60.]);
        let s = stats(v, 1);
        assert_eq!((s.low1, s.p99_ms, s.excluded), (20., 10., 1));
    }
    #[test]
    fn columns() {
        let f = std::env::temp_dir().join(format!("stride-{}.csv", std::process::id()));
        std::fs::write(&f,"\u{feff}Application,ProcessID,SwapChainAddress,msBetweenPresents,DisplayedTime\n\"x,y\",1,A,10,NA\nx,1,B,0,20\nx,2,B,30,40\n").unwrap();
        let s = analyze(&f).unwrap();
        std::fs::remove_file(f).unwrap();
        assert_eq!(s.len(), 4);
        assert_eq!(s["x,y / 1 / A / msBetweenPresents"].avg_fps, 100.);
    }
}
