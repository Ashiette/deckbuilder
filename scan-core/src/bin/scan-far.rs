//! For choosing the limits in lib.rs: how different cards are from the index, the right one against the closest
//! other one. scan-far <index> <folder with photos.json> [every]
use khonsu_scan::{Scanner, image::Rgb, index::Index, index::uuid};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let s = Scanner::new(Index::read(&std::fs::read(&a[1])?)?, include_bytes!("../../data/reader.onnx"))?;
    let list: serde_json::Value = serde_json::from_slice(&std::fs::read(format!("{}/photos.json", a[2]))?)?;
    let guide: [f32; 4] = serde_json::from_value(list["guide"].clone())?;
    let every: usize = a.get(3).map_or(1, |n| n.parse().unwrap());
    let names: std::collections::HashMap<String, u32> = s.index.sides.iter().map(|s| (uuid(&s.id), s.name)).collect();
    let photos: Vec<&serde_json::Value> = list["photos"].as_array().unwrap().iter().step_by(every).collect();
    let all: Vec<(Option<u32>, Vec<(u32, u16)>)> = std::thread::scope(|sc| {
        let work: Vec<_> = (0..10).map(|k| { let (s, photos, names, a) = (&s, &photos, &names, &a); sc.spawn(move || photos.iter().skip(k).step_by(10).map(|p| {
            let img = Rgb::from_jpeg(&std::fs::read(format!("{}/{}", a[2], p["file"].as_str().unwrap())).unwrap()).unwrap();
            (p["id"].as_str().and_then(|i| names.get(i).copied()), s.closest_card(&img, guide))
        }).collect::<Vec<_>>()) }).collect();
        work.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    for step in 0..3 {
        let of = |right: bool| { let mut v: Vec<u16> = all.iter().filter_map(|(n, r)| r.get(step).filter(|c| (Some(c.0) == *n) == right)).map(|c| c.1).collect(); v.sort(); v };
        let show = |v: &[u16]| [0, 1, 5, 10, 25, 50, 75, 90, 95, 99, 100].map(|p| v.get((v.len().saturating_sub(1)) * p / 100).copied().unwrap_or(0));
        println!("step {step}: right {} {:?}\n        wrong {} {:?}", of(true).len(), show(&of(true)), of(false).len(), show(&of(false)));
    }
    Ok(())
}
