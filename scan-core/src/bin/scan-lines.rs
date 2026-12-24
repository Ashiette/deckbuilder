//! Recognises pictures named on the standard input, one line each: a JSON object {file, guide?, deep?, known?};
//! answers one line of JSON each: scan-lines <index>. For trying the app's screen without a phone.
use khonsu_scan::{Effort, Scanner, index::Index};
use std::io::BufRead;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let index = std::env::args().nth(1).ok_or("scan-lines <index>")?;
    let s = Scanner::new(Index::read(&std::fs::read(index)?)?, include_bytes!("../../data/reader.onnx"))?;
    for line in std::io::stdin().lock().lines() {
        let q: serde_json::Value = serde_json::from_str(&line?)?;
        let jpeg = std::fs::read(q["file"].as_str().ok_or("no file")?)?;
        let began = std::time::Instant::now();
        let found = match serde_json::from_value::<[f32; 4]>(q["guide"].clone()) {
            Ok(g) => s.recognise_frame(&jpeg, g, Effort { deep: q["deep"] == true, known: q["known"].as_str(), glance: q["glance"] == true })?,
            Err(_) => s.recognise_photo(&jpeg)?,
        };
        eprintln!("{:.0} ms {}", began.elapsed().as_secs_f32() * 1000.0, found.as_ref().map_or("nothing", |f| &f.printings[0].name));
        println!("{}", serde_json::to_string(&found)?);
    }
    Ok(())
}
