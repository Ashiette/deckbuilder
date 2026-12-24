//! build-symbols <sym.json: [set, frame, rarity, id]…> <folder of <id>.jpg> <out>: averages the set symbols.
use khonsu_scan::image::{Rgb, whole};
use khonsu_scan::symbols::{Map, Symbols, map};
use std::collections::BTreeMap;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let list: Vec<[String; 4]> = serde_json::from_slice(&std::fs::read(&a[1])?)?;
    let mut groups: BTreeMap<(String, u8), Vec<Map>> = BTreeMap::new();
    for [set, frame, _, id] in &list {
        let Some(img) = std::fs::read(format!("{}/{id}.jpg", a[2])).ok().and_then(|b| Rgb::from_jpeg(&b).ok()) else { continue };
        let frame = match frame.as_str() {
            "1993" | "1997" => 93,
            "2003" => 3,
            "2015" => 15,
            _ => 0,
        };
        groups.entry((set.clone(), frame)).or_default().push(map(&img, &whole(img.w, img.h)));
    }
    let mut out = Symbols::default();
    let mut left = Vec::new();
    for ((set, frame), maps) in &groups {
        let like = out.learn(set, *frame, maps).unwrap_or(0.0);
        if like <= 0.6 {
            left.push(format!("{set}/{frame} {like:.2}"));
        }
    }
    let bytes = out.write();
    std::fs::write(&a[3], &bytes)?;
    println!("{} symbols, {} bytes; {} sets without one symbol: {}", out.len(), bytes.len(), left.len(), left.join(", "));
    Ok(())
}
