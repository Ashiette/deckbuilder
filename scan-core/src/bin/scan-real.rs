//! Real photos: scan-real <index> <folder with list.json: file, guide, name, set, tag> writes found.json there.
use khonsu_scan::{Scanner, index::Index};
use std::collections::BTreeMap;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let scanner = Scanner::new(Index::read(&std::fs::read(&a[1])?)?, include_bytes!("../../data/reader.onnx"))?;
    let list: Vec<serde_json::Value> = serde_json::from_slice(&std::fs::read(format!("{}/list.json", a[2]))?)?;
    let one = |p: &serde_json::Value| {
        let jpeg = std::fs::read(format!("{}/{}", a[2], p["file"].as_str().unwrap())).unwrap();
        match serde_json::from_value::<[f32; 4]>(p["guide"].clone()) {
            Ok(g) => scanner.recognise_jpeg(&jpeg, g).unwrap(),
            Err(_) => scanner.recognise_photo(&jpeg).unwrap(),
        }
    };
    let began = std::time::Instant::now();
    let found: Vec<_> = std::thread::scope(|sc| {
        let work: Vec<_> = (0..10).map(|k| { let (one, list) = (&one, &list); sc.spawn(move || list.iter().skip(k).step_by(10).map(one).collect::<Vec<_>>()) }).collect();
        let mut parts: Vec<_> = work.into_iter().map(|w| w.join().unwrap().into_iter()).collect();
        (0..list.len()).map(|i| parts[i % 10].next().unwrap()).collect()
    });
    println!("{:.0} ms each, 10 at a time", began.elapsed().as_millis() as f32 / list.len() as f32 * 10.0);
    // photos, card right, set right (when known), exact said, exact wrong, wrong card
    let mut tally: BTreeMap<&str, [usize; 7]> = BTreeMap::new();
    for (p, f) in list.iter().zip(&found) {
        let (tag, want) = (p["tag"].as_str().unwrap(), p["name"].as_str());
        let plain = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
        let first = f.as_ref().map(|f| &f.printings[0]);
        let right = first.zip(want).is_some_and(|(q, w)| plain(&q.name).starts_with(&plain(w)));
        let set = p["set"].as_str();
        let set_right = right && first.zip(set).is_some_and(|(q, s)| q.set == s);
        println!("{} {:<14} {:<24} {:<5}{} -> {}", p["file"].as_str().unwrap(), tag, want.unwrap_or("?"), set.unwrap_or("?"),
            if want.is_none() { "    " } else if !right { " BAD" } else if set.is_some() && !set_right { " set" } else { "    " },
            f.as_ref().map_or("nothing".into(), |f| format!("{} {} {} exact {} diff {} of {} {:?}", f.printings[0].name, f.printings[0].set, f.printings[0].number, f.exact, f.difference, f.printings.len(), f.read)));
        if want.is_none() { continue }
        for key in [tag, "~ all"] {
            let e = tally.entry(key).or_default();
            let exact = f.as_ref().is_some_and(|f| f.exact);
            for (i, v) in [true, right, set.is_some(), set_right, exact, exact && (!right || set.is_some() && !set_right), f.is_some() && !right].into_iter().enumerate() {
                e[i] += v as usize;
            }
        }
    }
    println!("{:<22}{:>7}{:>8}{:>10}{:>8}{:>8}{:>8}", "", "photos", "card", "set right", "exact", "false x", "wrong");
    for (k, v) in &tally {
        println!("{k:<22}{:>7}{:>8}{:>10}{:>8}{:>8}{:>8}", v[0], v[1], format!("{}/{}", v[3], v[2]), v[4], v[5], v[6]);
    }
    std::fs::write(format!("{}/found.json", a[2]), serde_json::to_vec(&found)?)?;
    Ok(())
}
