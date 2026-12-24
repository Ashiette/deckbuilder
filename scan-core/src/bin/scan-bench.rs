//! How well cards are recognised on test photos: scan-bench <index> <folder with photos.json> [--misses] [--unknown]
//! --unknown: the photos' cards are first taken out of the index, so every answer is a false alarm.
use khonsu_scan::{Scanner, index::Index};
use std::collections::BTreeMap;
use std::io::Write;
use std::time::Instant;

/// Cards the scanner has never seen, and pictures without a card: it should say nothing.
fn unknown(index: Index, model: &'static [u8], folder: &str, every: usize) -> Result<(), Box<dyn std::error::Error>> {
    let list: serde_json::Value = serde_json::from_slice(&std::fs::read(format!("{folder}/photos.json"))?)?;
    let guide: [f32; 4] = serde_json::from_value(list["guide"].clone())?;
    let photos: Vec<&serde_json::Value> = list["photos"].as_array().unwrap().iter().step_by(every).collect();
    let photos = &photos;
    let ids: std::collections::HashSet<&str> = photos.iter().filter_map(|p| p["id"].as_str()).collect();
    let gone: std::collections::HashSet<u32> = index.sides.iter().filter(|s| ids.contains(khonsu_scan::index::uuid(&s.id).as_str())).map(|s| s.name).collect();
    let sides = index.sides.iter().filter(|s| !gone.contains(&s.name)).cloned().collect();
    let scanner = Scanner::new(Index::new(index.date.clone(), index.names.clone(), index.sets.clone(), sides), model)?.threads(10);
    let all: Vec<_> = std::thread::scope(|sc| {
        let work: Vec<_> = (0..10).map(|k| { let s = &scanner; sc.spawn(move || photos.iter().skip(k).step_by(10).map(|p| {
            let jpeg = std::fs::read(format!("{folder}/{}", p["file"].as_str().unwrap())).unwrap();
            (p["level"].as_str().unwrap(), p["file"].as_str().unwrap(), s.recognise_jpeg(&jpeg, guide).unwrap())
        }).collect::<Vec<_>>()) }).collect();
        work.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    let mut tally: BTreeMap<&str, [usize; 3]> = BTreeMap::new();
    for (level, file, found) in &all {
        let e = tally.entry(level).or_default();
        e[0] += 1;
        if let Some(f) = found {
            e[1] += 1;
            e[2] += f.exact as usize;
            println!("{file}: {} {} {} exact {} diff {} {:?}", f.printings[0].name, f.printings[0].set, f.printings[0].number, f.exact, f.difference, f.read);
        }
    }
    tally.iter().for_each(|(l, v)| println!("{l}: {} photos of unknown cards, {} false alarms, {} of them said exact", v[0], v[1], v[2]));
    Ok(())
}

/// A stamped promo and its ordinary card are printed the same: either is right.
fn twins(s: &Scanner, a: u32, b: u32) -> bool {
    use khonsu_scan::{index::LIST, text::{printed_number, printed_set}};
    let of = |i: u32| (printed_set(&s.index, i), printed_number(&s.index.sides[i as usize].number).to_string(), s.index.sides[i as usize].flags & LIST);
    a == b || of(a) == of(b)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let model: &'static [u8] = include_bytes!("../../data/reader.onnx");
    let t = Instant::now();
    // --every=5: one photo in five, for a quick look.
    let every: usize = a.iter().find_map(|x| x.strip_prefix("--every=")?.parse().ok()).unwrap_or(1);
    let index = Index::read(&std::fs::read(&a[1])?)?;
    if a.iter().any(|x| x == "--unknown") {
        return unknown(index, model, &a[2], every);
    }
    let scanner = Scanner::new(index, model)?.threads(10);
    println!("ready in {:?}", t.elapsed());
    let list: serde_json::Value = serde_json::from_slice(&std::fs::read(format!("{}/photos.json", a[2]))?)?;
    let guide: [f32; 4] = serde_json::from_value(list["guide"].clone())?;
    // --clues=file: what the ranking is trained on.
    let clues = a.iter().find_map(|x| x.strip_prefix("--clues=")).map(|f| std::sync::Mutex::new(std::io::BufWriter::new(std::fs::File::create(f).unwrap())));
    let misses = a.iter().any(|x| x == "--misses");
    let known: std::collections::HashMap<String, (String, u8)> =
        scanner.index.sides.iter().map(|s| (khonsu_scan::index::uuid(&s.id), (scanner.index.names[s.name as usize].clone(), s.frame))).collect();
    // photos, card right, printing right, among the choices, "exact" said, "exact" wrong, wrong card, off corners
    let photos: Vec<&serde_json::Value> = list["photos"].as_array().unwrap().iter().step_by(every).filter(|p| known.contains_key(p["id"].as_str().unwrap())).collect();
    let one = |p: &serde_json::Value| -> (String, u8, [usize; 11], f32) {
        let id = p["id"].as_str().unwrap();
        let (name, frame) = &known[id];
        let file = p["file"].as_str().unwrap();
        let jpeg = std::fs::read(format!("{}/{file}", a[2])).unwrap();
        let t = Instant::now();
        let found = scanner.recognise_jpeg(&jpeg, guide).unwrap();
        let ms = t.elapsed().as_secs_f32() * 1000.0;
        let mut r = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let mut note = "nothing found".to_string();
        if let (Some(f), Some(out)) = (&found, &clues) {
            let me = scanner.index.sides.iter().position(|s| khonsu_scan::index::uuid(&s.id) == id).unwrap() as u32;
            let right: Vec<usize> = (0..f.clues.len()).filter(|&k| twins(&scanner, f.clues[k].0, me)).collect();
            let t: Vec<_> = f.clues.iter().map(|(i, c)| (khonsu_scan::index::uuid(&scanner.index.sides[*i as usize].id), c)).collect();
            let line = serde_json::json!({"file": file, "id": id, "right": right, "clues": t});
            writeln!(out.lock().unwrap(), "{line}").unwrap();
        }
        if let Some(f) = &found {
            let first = &f.printings[0];
            r[1] = (first.name == *name) as usize;
            let t = scanner.index.sides.iter().position(|s| khonsu_scan::index::uuid(&s.id) == id).unwrap() as u32;
            let twin = first.name == *name && scanner.index.sides.iter().position(|s| khonsu_scan::index::uuid(&s.id) == first.scryfall_id).is_some_and(|i| twins(&scanner, i as u32, t));
            r[2] = (first.scryfall_id == id || twin) as usize;
            r[3] = f.printings.iter().any(|q| q.scryfall_id == id) as usize;
            r[4] = f.exact as usize;
            // The foil sign, on cards that only exist foil or only without: known, right, wrong.
            let s = &scanner.index.sides[t as usize];
            let (plain, foil) = (s.flags & khonsu_scan::index::HAS_NORMAL != 0, s.flags & khonsu_scan::index::HAS_FOIL != 0);
            if plain != foil && s.frame == 15 && s.year >= 2015 {
                r[8] = 1;
                r[9] = (f.star[if foil { 0 } else { 1 }] > 0.6) as usize;
                r[10] = (f.star[if foil { 1 } else { 0 }] > 0.6) as usize;
                if misses && r[10] == 1 {
                    println!("FOIL {file} {} {} is {}", s.year, scanner.printing(t).set, if foil { "foil" } else { "ordinary" });
                }
            }
            r[5] = (f.exact && r[2] == 0) as usize;
            r[6] = 1 - r[1];
            let c: Vec<[f32; 2]> = serde_json::from_value(p["corners"].clone()).unwrap();
            r[7] = (0..4).any(|i| (c[i][0] - f.corners[i][0]).hypot(c[i][1] - f.corners[i][1]) > 0.02) as usize;
            note = format!("{} {} {} exact {} diff {} of {} off {} {:?}", first.name, first.set, first.number, f.exact, f.difference, f.printings.len(), r[7], f.read);
        }
        if misses && r[2] == 0 {
            let s = scanner.index.sides.iter().position(|s| khonsu_scan::index::uuid(&s.id) == id).unwrap();
            let t = scanner.printing(s as u32);
            println!("{file} | {} {} {} | {note}", t.name, t.set, t.number);
        }
        if let (Some(f), true) = (&found, misses) {
            let c: Vec<[f32; 2]> = serde_json::from_value(p["corners"].clone()).unwrap();
            let far = (0..4).map(|i| ((c[i][0] - f.corners[i][0]) * 0.75).hypot(c[i][1] - f.corners[i][1])).fold(0.0, f32::max);
            println!("OFF {file} {far:.4} {} {}", r[1], r[2]);
        }
        (p["level"].as_str().unwrap().to_string(), *frame, r, ms)
    };
    let results: Vec<_> = std::thread::scope(|sc| {
        let work: Vec<_> = (0..10).map(|k| { let (one, photos) = (&one, &photos); sc.spawn(move || photos.iter().skip(k).step_by(10).map(|p| one(p)).collect::<Vec<_>>()) }).collect();
        work.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    let mut tally: BTreeMap<String, [usize; 11]> = BTreeMap::new();
    let mut ms = Vec::new();
    for (level, frame, r, t) in results {
        ms.push(t);
        for key in [level.clone(), format!("  {level} frame {frame}"), "~ all".to_string()] {
            let e = tally.entry(key).or_default();
            (0..11).for_each(|i| e[i] += r[i]);
        }
    }
    println!("{:<20}{:>7}{:>8}{:>10}{:>9}{:>8}{:>8}{:>8}{:>8}   foil: known right wrong", "", "photos", "card %", "printing %", "listed %", "exact %", "false x", "wrong", "off");
    for (k, v) in &tally {
        let pc = |i: usize| 100.0 * v[i] as f32 / v[0] as f32;
        println!("{k:<20}{:>7}{:>8.1}{:>10.1}{:>9.1}{:>8.1}{:>8}{:>8}{:>8}{:>14}{:>6}{:>6}", v[0], pc(1), pc(2), pc(3), pc(4), v[5], v[6], v[7], v[8], v[9], v[10]);
    }
    ms.sort_by(f32::total_cmp);
    if !ms.is_empty() {
        println!("time: half under {:.0} ms, 95% under {:.0} ms", ms[ms.len() / 2], ms[ms.len() * 95 / 100]);
    }
    Ok(())
}
