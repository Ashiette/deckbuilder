//! Tables with several cards: scan-tables <index> <folder with photos.json from tables.py> [--far] [--time]
//! Each card by how much of it shows: found (a card is there), named, named wrongly; and cards seen where none is.
use khonsu_scan::{Effort, Scanner, find::tall, image::{Quad, Rgb}, index::{Index, uuid}};
use std::collections::{BTreeMap, HashMap};

type Card = (String, Quad, f32);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let has = |x: &str| a.iter().any(|v| v == x);
    let scanner = Scanner::new(Index::read(&std::fs::read(&a[1])?)?, include_bytes!("../../data/reader.onnx"))?;
    let known: HashMap<String, u32> = scanner.index.sides.iter().map(|s| (uuid(&s.id), s.name)).collect();
    let list: serde_json::Value = serde_json::from_slice(&std::fs::read(format!("{}/photos.json", a[2]))?)?;
    let photos: Vec<(String, String, Vec<Card>)> = list["photos"].as_array().unwrap().iter().map(|p| {
        let cards = p["cards"].as_array().unwrap().iter().map(|c| (c["id"].as_str().unwrap().into(), serde_json::from_value(c["corners"].clone()).unwrap(), c["shows"].as_f64().unwrap() as f32)).collect();
        (p["file"].as_str().unwrap().into(), p["level"].as_str().unwrap().into(), cards)
    }).collect();
    let far = |a: &Quad, b: &Quad| (0..4).map(|i| ((a[i][0] - b[i][0]) * 0.75).hypot(a[i][1] - b[i][1])).sum::<f32>() / 4.0;
    let one = |(file, kind, cards): &(String, String, Vec<Card>)| {
        let img = Rgb::from_jpeg(&std::fs::read(format!("{}/{file}", a[2])).unwrap()).unwrap();
        let mut rows: Vec<(String, [f32; 6])> = Vec::new();
        let mut notes = Vec::new();
        let (spots, near): (Vec<(Quad, Option<u32>)>, Vec<(u32, u16, u16)>) = if has("--far") {
            let (t, c) = scanner.closest_cards(&img);
            (t.spots.iter().map(|s| (s.card.map(|p| [p[0] / img.w as f32, p[1] / img.h as f32]), None)).collect(), c)
        } else {
            let all = scanner.scan(&img, Effort::FULL);
            (all.iter().map(|c| (c.corners, c.found.as_ref().map(|f| known[&f.printings[0].scryfall_id]))).collect(), vec![])
        };
        let mut used = vec![false; spots.len()];
        for (id, q, shows) in cards {
            let Some(&name) = known.get(id) else { continue };
            let best = (0..spots.len()).min_by(|&x, &y| far(&spots[x].0, q).total_cmp(&far(&spots[y].0, q))).filter(|&i| far(&spots[i].0, q) < 0.1 * tall(q));
            let band = match shows { v if *v > 0.95 => "1 whole", v if *v > 0.6 => "2 over 60 %", v if *v > 0.35 => "3 over 35 %", v if *v > 0.2 => "4 over 20 %", v if *v > 0.1 => "5 over 10 %", _ => "6 less" };
            let (mut found, mut right, mut wrong) = (0.0, 0.0, 0.0);
            if let Some(i) = best {
                used[i] = true;
                found = 1.0;
                right = (spots[i].1 == Some(name)) as u8 as f32;
                wrong = spots[i].1.is_some_and(|n| n != name) as u8 as f32;
                if let Some(c) = near.get(i) {
                    notes.push(format!("FAR {band:.1} {} {} {}", (c.0 == name) as u8, c.1, c.2));
                }
                if wrong > 0.0 {
                    let there = cards.iter().any(|c| known.get(&c.0) == spots[i].1.as_ref());
                    notes.push(format!("WRONG{} {file} shows {shows} {} -> {}", if there { " neighbour" } else { "" }, scanner.index.names[name as usize], scanner.index.names[spots[i].1.unwrap() as usize]));
                }
            }
            for key in [band.to_string(), format!("{kind} {}", if *shows > 0.35 { "well shown" } else { "hidden" })] {
                rows.push((key, [1.0, found, right, wrong, best.map_or(0.0, |i| (far(&spots[i].0, q) < 0.02 * tall(q)) as u8 as f32), 0.0]));
            }
        }
        for (i, _) in used.iter().enumerate().filter(|(_, u)| !**u) {
            rows.push(("9 no such card".into(), [1.0, 1.0, 0.0, spots[i].1.is_some() as u8 as f32, 0.0, 0.0]));
            if let Some(n) = spots[i].1 {
                notes.push(format!("INVENTED{} {file} -> {}", if cards.iter().any(|c| known.get(&c.0) == Some(&n)) { " neighbour" } else { "" }, scanner.index.names[n as usize]));
            }
            if let Some(c) = near.get(i) {
                notes.push(format!("FAR 9 0 {} {}", c.1, c.2));
            }
        }
        if cards.is_empty() {
            rows.push(("0 empty tables".into(), [1.0, !spots.is_empty() as u8 as f32, 0.0, spots.iter().any(|s| s.1.is_some()) as u8 as f32, 0.0, 0.0]));
        }
        (rows, notes)
    };
    let workers = 8;
    let done: Vec<_> = std::thread::scope(|sc| {
        let work: Vec<_> = (0..workers).map(|k| { let (one, photos) = (&one, &photos); sc.spawn(move || photos.iter().skip(k).step_by(workers).map(one).collect::<Vec<_>>()) }).collect();
        work.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    let mut tally: BTreeMap<String, [f32; 6]> = BTreeMap::new();
    for (rows, notes) in done {
        notes.iter().for_each(|n| println!("{n}"));
        for (k, r) in rows {
            tally.entry(k).or_default().iter_mut().zip(r).for_each(|(a, b)| *a += b);
        }
    }
    println!("{:<22}{:>7}{:>9}{:>9}{:>9}{:>9}", "", "cards", "found", "corners", "named", "wrong");
    for (k, v) in tally {
        println!("{k:<22}{:>7}{:>8.1}%{:>8.1}%{:>8.1}%{:>8.1}%", v[0], 100.0 * v[1] / v[0], 100.0 * v[4] / v[0], 100.0 * v[2] / v[0], 100.0 * v[3] / v[0]);
    }
    if has("--time") {
        let mut t: BTreeMap<usize, Vec<f32>> = BTreeMap::new();
        for (file, _, cards) in photos.iter().take(150) {
            let jpeg = std::fs::read(format!("{}/{file}", a[2]))?;
            let began = std::time::Instant::now();
            std::hint::black_box(scanner.scan_jpeg(&jpeg, Effort::default())?);
            t.entry(cards.len().min(10)).or_default().push(began.elapsed().as_secs_f32() * 1000.0);
        }
        for (n, mut v) in t {
            v.sort_by(f32::total_cmp);
            println!("{n} cards: half under {:.0} ms, worst {:.0} ms ({} photos)", v[v.len() / 2], v[v.len() - 1], v.len());
        }
    }
    Ok(())
}
