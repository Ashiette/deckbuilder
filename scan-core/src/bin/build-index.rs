//! Builds the card index from Scryfall's card list and small pictures (see scripts/build-scan-index.sh).
//! build-index <default-cards.jsonl.gz> <folder of <id>_<side>.jpg> <date> <index out>
//! build-index --missing <default-cards.jsonl.gz> <folder>: the pictures to download, as a curl configuration.

use khonsu_scan::fingerprint::fingerprint;
use khonsu_scan::image::{Rgb, whole};
use khonsu_scan::index::*;
use serde_json::Value;
use std::io::{BufRead, BufReader};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let (cards, pictures, made) = match &a[1..] {
        [m, cards, pictures] if m == "--missing" => (cards, pictures, None),
        [cards, pictures, date, out] => (cards, pictures, Some((date, out))),
        _ => return Err("build-index <cards> <pictures> <date> <out>, or --missing <cards> <pictures>".into()),
    };
    let mut index = Builder::new(Index::default());
    let mut sides = Vec::new();
    let mut files = Vec::new();
    for line in BufReader::new(flate2::read::MultiGzDecoder::new(std::fs::File::open(cards)?)).lines() {
        let line = line?;
        let line = line.trim().trim_end_matches(',');
        if line.len() < 5 {
            continue;
        }
        for (side, url) in index.sides(&serde_json::from_str::<Value>(line)?) {
            files.push(format!("{pictures}/{}_{}.jpg", uuid(&side.id), (side.flags & BACK != 0) as u8));
            if made.is_none() && !std::path::Path::new(files.last().unwrap()).exists() {
                println!("url = \"{url}\"\noutput = \"{}\"", files.last().unwrap());
            }
            sides.push(side);
        }
    }
    let Some((date, out)) = made else { return Ok(()) };
    let threads = std::thread::available_parallelism()?.get().div_ceil(2);
    let size = sides.len().div_ceil(threads);
    let done: Vec<bool> = std::thread::scope(|sc| {
        let work: Vec<_> = sides
            .chunks_mut(size)
            .zip(files.chunks(size))
            .map(|(sides, files)| {
                sc.spawn(move || {
                    let one = |(s, f): (&mut Side, &String)| {
                        let Some(img) = std::fs::read(f).ok().and_then(|b| Rgb::from_jpeg(&b).ok()) else { return false };
                        s.print = fingerprint(&img.gray(), &whole(img.w, img.h)).bits;
                        true
                    };
                    sides.iter_mut().zip(files).map(one).collect::<Vec<_>>()
                })
            })
            .collect();
        work.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    let missing = done.iter().filter(|d| !**d).count();
    sides.into_iter().zip(&done).filter(|(_, ok)| **ok).for_each(|(s, _)| index.push(s));
    let index = index.finish(date.clone());
    let bytes = index.write();
    std::fs::write(out, &bytes)?;
    println!("{} sides, {} names, {} sets, {} pictures missing, {} bytes", index.sides.len(), index.names.len(), index.sets.len(), missing, bytes.len());
    Ok(())
}
