//! For choosing the limits in lib.rs: how different cards are from the index, the right one against the closest
//! other one. scan-far <index> <folder with photos.json> [every] [--unknown]
use khonsu_scan::{Scanner, image::Rgb, index::Index, index::uuid};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let mut index = Index::read(&std::fs::read(&a[1])?)?;
    let list: serde_json::Value = serde_json::from_slice(&std::fs::read(format!("{}/photos.json", a[2]))?)?;
    if a.iter().any(|x| x == "--unknown") {
        let ids: std::collections::HashSet<&str> = list["photos"].as_array().unwrap().iter().filter_map(|p| p["id"].as_str()).collect();
        let gone: std::collections::HashSet<u32> = index.sides.iter().filter(|s| ids.contains(uuid(&s.id).as_str())).map(|s| s.name).collect();
        let sides = index.sides.iter().filter(|s| !gone.contains(&s.name)).cloned().collect();
        index = Index::new(index.date.clone(), index.names.clone(), index.sets.clone(), sides);
    }
    let s = Scanner::new(index, include_bytes!("../../data/reader.onnx"))?;
    let guide: [f32; 4] = serde_json::from_value(list["guide"].clone())?;
    let every: usize = a.get(3).and_then(|n| n.parse().ok()).unwrap_or(1);
    let names: std::collections::HashMap<String, u32> = s.index.sides.iter().map(|s| (uuid(&s.id), s.name)).collect();
    let photos: Vec<&serde_json::Value> = list["photos"].as_array().unwrap().iter().step_by(every).collect();
    let all: Vec<(Option<u32>, Vec<(u32, u16, u16)>)> = std::thread::scope(|sc| {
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
    // Accepted under each limit, by how far ahead it must be: right / wrong.
    for limit in [90, 110, 130, 150, 170, 200] {
        let n = |right: bool, ahead: u16| all.iter().filter(|(n, r)| r.last().is_some_and(|c| (Some(c.0) == *n) == right && c.1 <= limit && c.2 >= ahead)).count();
        println!("under {limit}: {}", [0, 10, 20, 30, 40, 50, 60].map(|a| format!("ahead {a}: {}/{}", n(true, a), n(false, a))).join("  "));
    }
    Ok(())
}
