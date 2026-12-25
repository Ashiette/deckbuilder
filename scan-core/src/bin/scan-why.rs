//! Why a card is not recognised: scan-why <index> <pictures…>: each card found, how sure, how much shows, the closest card.
use khonsu_scan::{Scanner, image::Rgb, index::Index};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let s = Scanner::new(Index::read(&std::fs::read(&a[1])?)?, include_bytes!("../../data/reader.onnx"))?;
    for f in &a[2..] {
        let img = Rgb::from_jpeg(&std::fs::read(f)?)?;
        let (table, near) = s.closest_cards(&img);
        println!("{f}");
        for (i, (c, n)) in table.spots.iter().zip(near).enumerate() {
            let at = c.card.map(|p| [(p[0] / img.w as f32 * 100.0) as i32, (p[1] / img.h as f32 * 100.0) as i32]);
            println!("  sure {:.2} shows {:.2} {at:?} {} {} ahead {}", c.sure, table.shows(i, [0.0, 0.0, 1.0, 1.0]), s.index.names.get(n.0 as usize).map_or("?", |n| n), n.1, n.2);
        }
    }
    Ok(())
}
