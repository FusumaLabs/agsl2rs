//! The circuits of Mission S as data, fitted like the app's `MissionSTracks` does it: Catmull-Rom smoothing,
//! resampling to 96 points, fitting to -1..1, seven relaxing passes.

use std::f64::consts::PI;

use regex::Regex;

use crate::error::{Error, Result};

const N: usize = 96;

type P = (f64, f64);

fn data(kotlin: &str) -> Result<Vec<(String, Vec<P>)>> {
    let from = kotlin
        .find("val tracks")
        .ok_or_else(|| Error::new("no `val tracks` in the Kotlin file"))?;
    let to = kotlin
        .find("private fun pts")
        .ok_or_else(|| Error::new("no `private fun pts` in the Kotlin file"))?;
    let block = &kotlin[from..to];
    let item = Regex::new(r"(?s)//\s*([^\n]*?)\.?\n\s*pts\((.*?)\),\n")
        .map_err(|e| Error::new(e.to_string()))?;
    let pair = Regex::new(r"(-?[\d.]+)f to (-?[\d.]+)f").map_err(|e| Error::new(e.to_string()))?;
    let mut out = Vec::new();
    for m in item.captures_iter(block) {
        let (name, body) = (m[1].to_string(), &m[2]);
        let pts = if body.contains("figureEight") {
            (0..18)
                .map(|i| {
                    let t = f64::from(i) / 18.0 * 2.0 * PI;
                    (
                        0.95 * t.sin() + 0.12 * (2.0 * t).sin(),
                        0.48 * (2.0 * t).sin() + 0.08 * t.cos(),
                    )
                })
                .collect()
        } else if body.contains("greenHell") {
            (0..40)
                .map(|i| {
                    let t = f64::from(i) / 40.0 * 2.0 * PI;
                    let r = 1.0 + 0.16 * (7.0 * t).sin() + 0.10 * (12.0 * t + 1.0).sin();
                    (
                        r * t.cos(),
                        0.42 * (1.0 + 0.2 * (9.0 * t).sin()) * r * t.sin(),
                    )
                })
                .collect()
        } else {
            let mut v = Vec::new();
            for c in pair.captures_iter(body) {
                let parse = |s: &str| {
                    s.parse::<f64>()
                        .map_err(|e| Error::new(format!("track {name}: {e}")))
                };
                v.push((parse(&c[1])?, parse(&c[2])?));
            }
            v
        };
        out.push((name, pts));
    }
    Ok(out)
}

fn cr(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    0.5 * (2.0 * p1
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t * t
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t.powf(3.0))
}

fn smooth(c: &[P]) -> Vec<P> {
    let n = c.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (p0, p1, p2, p3) = (c[(i + n - 1) % n], c[i], c[(i + 1) % n], c[(i + 2) % n]);
        for s in 0..24 {
            let t = f64::from(s) / 24.0;
            out.push((cr(p0.0, p1.0, p2.0, p3.0, t), cr(p0.1, p1.1, p2.1, p3.1, t)));
        }
    }
    out
}

fn resample(dense: &[P]) -> Vec<P> {
    let n = dense.len();
    let mut cum = vec![0.0];
    for i in 0..n {
        let (a, b) = (dense[i], dense[(i + 1) % n]);
        cum.push(cum[i] + (b.0 - a.0).hypot(b.1 - a.1));
    }
    let total = cum[n];
    let mut seg = 0;
    (0..N)
        .map(|k| {
            let target = total * k as f64 / N as f64;
            while seg < n - 1 && cum[seg + 1] < target {
                seg += 1;
            }
            let (a, b) = (dense[seg], dense[(seg + 1) % n]);
            let ln = (cum[seg + 1] - cum[seg]).max(1e-6);
            let f = (target - cum[seg]) / ln;
            (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
        })
        .collect()
}

fn fit(p: &[P]) -> Vec<P> {
    let fold =
        |f: fn(f64, f64) -> f64, pick: fn(&P) -> f64| p.iter().map(pick).fold(pick(&p[0]), f);
    let (minx, maxx) = (fold(f64::min, |q| q.0), fold(f64::max, |q| q.0));
    let (miny, maxy) = (fold(f64::min, |q| q.1), fold(f64::max, |q| q.1));
    let (cx, cy) = ((minx + maxx) / 2.0, (miny + maxy) / 2.0);
    let tall = (maxy - miny) > (maxx - minx);
    let scale = 2.0 / (maxx - minx).max(maxy - miny);
    let mut out: Vec<P> = p
        .iter()
        .map(|&(x, y)| {
            let (dx, dy) = ((x - cx) * scale, -(y - cy) * scale);
            if tall { (dy, dx) } else { (dx, dy) }
        })
        .collect();
    for _ in 0..7 {
        out = (0..N)
            .map(|i| {
                let (a, b, c) = (out[(i + N - 1) % N], out[i], out[(i + 1) % N]);
                (
                    0.25 * a.0 + 0.5 * b.0 + 0.25 * c.0,
                    0.25 * a.1 + 0.5 * b.1 + 0.25 * c.1,
                )
            })
            .collect();
    }
    out
}

/// The Rust source of `th_missions_tracks.rs` from the Kotlin file of the app's tracks.
///
/// # Errors
/// If the Kotlin file is not in the expected shape.
pub fn render(kotlin: &str) -> Result<String> {
    let tracks: Vec<(String, Vec<P>)> = data(kotlin)?
        .into_iter()
        .map(|(n, p)| (n, fit(&resample(&smooth(&p)))))
        .collect();
    let rows: Vec<String> = tracks
        .iter()
        .map(|(n, t)| {
            let flat: Vec<String> = t
                .iter()
                .flat_map(|q| [format!("{:.4}", q.0), format!("{:.4}", q.1)])
                .collect();
            format!("    // {n}\n    [{}],", flat.join(", "))
        })
        .collect();
    Ok(format!(
        "//! The circuits of Mission S as data: {} closed polylines of {N} points each (x, y pairs, about -1..1).\n//!\n\
         //! Generated by `agsl2rs tracks` from the track data of the theme: stylised outlines, not survey\n\
         //! data, smoothed, resampled, fitted and relaxed the way the app does it.\n\n\
         #![allow(missing_docs, clippy::all, reason = \"generated data\")]\n\n\
         /// Points per circuit.\npub const POINTS: usize = {N};\n\n/// The circuits.\n\
         pub const TRACKS: [[f32; {}]; {}] = [\n{}\n];\n",
        tracks.len(),
        N * 2,
        tracks.len(),
        rows.join("\n")
    ))
}
