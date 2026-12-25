//! Time of each kind of work: scan-time <index> <folder with photos.json> [how many]
use khonsu_scan::{Effort, Scanner, find::Finder, image::*, index::Index, look::*, reader::strip, text};
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let t = Instant::now();
    let s = Scanner::new(Index::read(&std::fs::read(&a[1])?)?, include_bytes!("../../data/reader.onnx"))?;
    println!("ready {:?}", t.elapsed());
    let finder = Finder::new(include_bytes!("../../data/find.onnx"), include_bytes!("../../data/fit.onnx"), 2)?;
    let list: serde_json::Value = serde_json::from_slice(&std::fs::read(format!("{}/photos.json", a[2]))?)?;
    let all = list["photos"].as_array().unwrap();
    let n: usize = a.get(3).map_or(40, |n| n.parse().unwrap());
    let names = ["decode", "find", "shrink", "fingerprint", "covered print", "closest", "read title", "read corner", "read copyright", "glance", "camera picture", "everything"];
    let mut sums: Vec<Vec<f64>> = vec![Vec::new(); names.len()];
    for p in (0..n).map(|i| &all[i * 7919 % all.len()]) {
        let bytes = std::fs::read(format!("{}/{}", a[2], p["file"].as_str().unwrap()))?;
        let mut k = 0;
        let mut lap = |t: Instant| { sums[k].push(t.elapsed().as_secs_f64() * 1000.0); k += 1; };
        let t = Instant::now(); let img = Rgb::from_jpeg(&bytes)?; lap(t);
        let t = Instant::now(); std::hint::black_box(finder.cards(&img)?); lap(t);
        let t = Instant::now(); let c = img.shrink(360); std::hint::black_box(c.gray()); lap(t);
        let q = whole(c.w, c.h);
        let t = Instant::now(); let f = fingerprint(&c, &q); lap(t);
        let t = Instant::now(); std::hint::black_box(covered(&c, &q, |p| p[0] < 100.0)); lap(t);
        let t = Instant::now(); std::hint::black_box(s.index.closest(&Matcher::new(&f), 12, 2500)); lap(t);
        let card = whole(img.w, img.h);
        for (area, y) in [(text::TITLE, 0.036), (text::CORNER, 0.018), (text::COPYRIGHT, 0.018)] {
            let st = strip(&img, &card, [area[0], 0.94, area[2], 0.94 + y * 1.4]);
            let t = Instant::now(); std::hint::black_box(s.read_strip(&st)); lap(t);
        }
        for e in [Effort { read: 0, ..Default::default() }, Effort::default(), Effort::FULL] {
            let t = Instant::now(); std::hint::black_box(s.scan_jpeg(&bytes, e)?); lap(t);
        }
    }
    for (name, mut v) in names.iter().zip(sums) {
        v.sort_by(f64::total_cmp);
        println!("{name:<16} half under {:>6.1} ms, 95 % under {:>6.1}, worst {:>6.1}", v[v.len() / 2], v[v.len() * 95 / 100], v[v.len() - 1]);
    }
    Ok(())
}
