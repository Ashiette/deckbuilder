//! Time of each kind of work: scan-time <index> <folder with photos.json> [how many]
use khonsu_scan::{Scanner, look::*, image::*, index::Index, outline, reader::strip, text};
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let t = Instant::now();
    let s = Scanner::new(Index::read(&std::fs::read(&a[1])?)?, include_bytes!("../../data/reader.onnx"))?;
    println!("ready {:?}", t.elapsed());
    let list: serde_json::Value = serde_json::from_slice(&std::fs::read(format!("{}/photos.json", a[2]))?)?;
    let guide: [f32; 4] = serde_json::from_value(list["guide"].clone())?;
    let all = list["photos"].as_array().unwrap();
    let n: usize = a.get(3).map_or(40, |n| n.parse().unwrap());
    let (mut sums, mut levels): ([f64; 11], std::collections::BTreeMap<String, Vec<f64>>) = ([0.0; 11], Default::default());
    for p in (0..n).map(|i| &all[i * 7919 % all.len()]) {
        let bytes = std::fs::read(format!("{}/{}", a[2], p["file"].as_str().unwrap()))?;
        let mut k = 0;
        let mut lap = |t: Instant| { sums[k] += t.elapsed().as_secs_f64() * 1000.0; k += 1; };
        let t = Instant::now(); let img = Rgb::from_jpeg(&bytes)?; lap(t);
        let t = Instant::now(); let c = img.shrink(outline::WORK); let g = c.gray(); lap(t);
        let t = Instant::now(); let q = outline::outlines(&g, guide, 12); lap(t);
        let t = Instant::now(); std::hint::black_box(outline::tilted(&g, 28)); lap(t);
        let t = Instant::now(); let f = fingerprint(&c, &q[0]); lap(t);
        let t = Instant::now(); std::hint::black_box(s.index.closest(&Matcher::new(&f), 12)); lap(t);
        let corners: [[f32; 2]; 4] = serde_json::from_value(p["corners"].clone()).unwrap_or([[0.1, 0.08], [0.9, 0.08], [0.9, 0.92], [0.1, 0.92]]);
        let card = corners.map(|c| [c[0] * img.w as f32, c[1] * img.h as f32]);
        for (area, y) in [(text::CORNER, 0.018), (text::COPYRIGHT, 0.018)] {
            let st = strip(&img, &card, [area[0], 0.94, area[2], 0.94 + y * 1.4]);
            let t = Instant::now(); std::hint::black_box(s.read_strip(&st)); lap(t);
        }
        let t = Instant::now(); std::hint::black_box(s.recognise(&img, guide)); let d = t.elapsed(); lap(t);
        let id = p["id"].as_str().unwrap_or("");
        let name = s.index.sides.iter().find(|c| khonsu_scan::index::uuid(&c.id) == id).map(|c| s.index.names[c.name as usize].as_str());
        let t = Instant::now(); std::hint::black_box(s.recognise_for(&img, guide, khonsu_scan::Effort { known: name, ..Default::default() })); lap(t);
        let t = Instant::now(); std::hint::black_box(s.recognise_for(&img, guide, khonsu_scan::Effort { glance: true, ..Default::default() })); lap(t);
        levels.entry(p["level"].as_str().unwrap().into()).or_default().push(d.as_secs_f64() * 1000.0);
    }
    let count = levels.values().map(|v| v.len()).sum::<usize>() as f64;
    for (name, v) in ["decode", "shrink", "outlines", "tilted", "fingerprint", "closest", "read corner", "read copyright", "recognise", "same card again", "first glance"].iter().zip(sums) {
        println!("{name:<16}{:>8.2} ms", v / count);
    }
    for (l, mut v) in levels {
        v.sort_by(f64::total_cmp);
        println!("{l:<10} half under {:>5.0} ms, worst {:>5.0} ms", v[v.len() / 2], v[v.len() - 1]);
    }
    Ok(())
}
