//! Recognises pictures named on the standard input, one line each: a JSON object {file, read?, known?};
//! answers one line of JSON each, every card found: scan-lines <index>. For trying the app's screen without a phone.
use khonsu_scan::{Effort, Scanner, index::Index};
use std::io::BufRead;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let index = std::env::args().nth(1).ok_or("scan-lines <index>")?;
    let s = Scanner::new(Index::read(&std::fs::read(index)?)?, include_bytes!("../../data/reader.onnx"))?;
    for line in std::io::stdin().lock().lines() {
        let q: serde_json::Value = serde_json::from_str(&line?)?;
        let jpeg = std::fs::read(q["file"].as_str().ok_or("no file")?)?;
        let began = std::time::Instant::now();
        let known: Vec<String> = serde_json::from_value(q["known"].clone()).unwrap_or_default();
        let found = s.scan_jpeg(&jpeg, Effort { read: q["read"].as_u64().map_or(1000, |n| n as usize), known: &known })?;
        eprintln!("{:.0} ms {:?}", began.elapsed().as_secs_f32() * 1000.0, found.iter().map(|c| c.found.as_ref().map(|f| &f.printings[0].name)).collect::<Vec<_>>());
        println!("{}", serde_json::to_string(&found)?);
    }
    Ok(())
}
