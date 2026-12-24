//! The scanner on drawn cards (no real card picture may be kept here): `cargo test --release`.

use khonsu_scan::image::{Rgb, whole};
use khonsu_scan::index::{Builder, Index, uuid};
use khonsu_scan::{Effort, Scanner, look, text};
use serde_json::json;

const READER: &[u8] = include_bytes!("../data/reader.onnx");
const GUIDE: [f32; 4] = [0.1, 0.08, 0.9, 0.92];

/// Always the same "random" numbers, 0 to 1.
fn dice(seed: u32) -> impl FnMut() -> f32 {
    let mut s = seed.wrapping_mul(2_654_435_761) | 1;
    move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        s as f32 / u32::MAX as f32
    }
}

/// A made-up card: black border, coloured frame, blobs for the art, a pale text box.
fn card(seed: u32) -> Rgb {
    let (w, h) = (300usize, 419usize);
    let mut r = dice(seed);
    let frame = [r() * 200.0 + 40.0, r() * 200.0 + 40.0, r() * 200.0 + 40.0];
    let blobs: Vec<[f32; 6]> = (0..9).map(|_| [r() * 300.0, 45.0 + r() * 185.0, 15.0 + r() * 55.0, r() * 255.0, r() * 255.0, r() * 255.0]).collect();
    let px = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| {
            let inside = |x0, y0, x1, y1| x >= x0 && x < x1 && y >= y0 && y < y1;
            let c = if inside(24, 46, 276, 230) {
                let near = blobs.iter().rev().find(|b| (x as f32 - b[0]).hypot(y as f32 - b[1]) < b[2]);
                near.map_or([90.0, 110.0, 130.0], |b| [b[3], b[4], b[5]])
            } else if inside(24, 262, 276, 385) {
                [225.0, 218.0, 205.0]
            } else if inside(13, 13, 287, 395) {
                frame
            } else {
                [18.0, 16.0, 14.0]
            };
            c.map(|v| v as u8)
        })
        .collect();
    Rgb { w, h, px }
}

/// The card on a grey table, `turn` in radians, in a picture of the camera's shape.
fn photo(card: &Rgb, turn: f32) -> Rgb {
    let (w, h) = (720usize, 960usize);
    let tall = 0.84 * h as f32 * 0.97;
    let (sin, cos) = turn.sin_cos();
    let px = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| {
            let (dx, dy) = (x as f32 - w as f32 / 2.0, y as f32 - h as f32 / 2.0);
            let (u, v) = ((dx * cos + dy * sin) / tall * 88.0 / 63.0 + 0.5, (dy * cos - dx * sin) / tall + 0.5);
            if (0.0..1.0).contains(&u) && (0.0..1.0).contains(&v) {
                card.at(u * card.w as f32 - 0.5, v * card.h as f32 - 0.5).map(|c| (c * 0.8 + 12.0) as u8)
            } else {
                [150, 146, 140]
            }
        })
        .collect();
    Rgb { w, h, px }
}

/// An index of drawn cards 0 to n.
fn index(n: u32) -> Index {
    let mut b = Builder::new(Index::default());
    for i in 0..n {
        let c = json!({"id": format!("{i:08x}-0000-4000-8000-000000000000"), "name": format!("Drawn Card {i}"), "set": "tst", "set_name": "Test Set",
            "collector_number": format!("{}", i + 1), "released_at": "2020-01-01", "frame": "2015", "border_color": "black", "games": ["paper"],
            "finishes": ["nonfoil"], "image_status": "highres_scan", "layout": "normal", "image_uris": {"small": "x"}});
        for (mut side, _) in b.sides(&c) {
            let img = card(i);
            side.print = look::fingerprint(&img, &whole(img.w, img.h)).bits;
            b.push(side);
        }
    }
    b.finish("2020-01-02".into())
}

#[test]
fn the_index_is_read_as_it_was_written() {
    let ix = index(5);
    let back = Index::read(&ix.write()).unwrap();
    assert_eq!((back.date.as_str(), &back.names, &back.sets, &back.sides), ("2020-01-02", &ix.names, &ix.sets, &ix.sides));
    assert!(Index::read(b"KHSCAN02another").is_err(), "made with another network");
    assert!(Index::read(&ix.write()[..200]).is_err(), "cut short");
}

#[test]
fn cards_are_found_straight_tilted_and_upside_down() {
    let s = Scanner::new(index(60), READER).unwrap();
    for (i, turn) in [(3, 0.0), (17, 0.06), (28, -0.2), (41, 0.3), (55, std::f32::consts::PI)] {
        let f = s.recognise(&photo(&card(i), turn), GUIDE).unwrap_or_else(|| panic!("card {i} turned {turn}"));
        assert_eq!(f.printings[0].name, format!("Drawn Card {i}"), "turned {turn}");
        assert!(f.difference < 90, "{}", f.difference);
        assert_eq!(f.foil, Some(false), "it only exists without foil");
        let middle: f32 = f.corners.iter().map(|c| c[0]).sum::<f32>() / 4.0;
        assert!((middle - 0.5).abs() < 0.01);
    }
}

#[test]
fn an_empty_table_or_an_unknown_card_is_nothing() {
    let s = Scanner::new(index(60), READER).unwrap();
    assert!(s.recognise(&Rgb { w: 720, h: 960, px: vec![[128; 3]; 720 * 960] }, GUIDE).is_none());
    assert!(s.recognise(&photo(&card(999), 0.0), GUIDE).is_none());
    assert!(s.recognise(&Rgb { w: 10, h: 10, px: vec![[0; 3]; 100] }, GUIDE).is_none());
}

#[test]
fn the_card_already_counted_is_only_checked() {
    let s = Scanner::new(index(20), READER).unwrap();
    let p = photo(&card(7), 0.0);
    let f = s.recognise_for(&p, GUIDE, Effort { known: Some("Drawn Card 7"), ..Default::default() }).unwrap();
    assert!(f.read.is_empty() && f.printings.len() == 1);
    assert_eq!(uuid(&s.index.sides[7].id), f.printings[0].scryfall_id);
    // Quick looks do not search for a card that is not in the frame's place.
    assert!(s.recognise_for(&photo(&card(7), 0.35), GUIDE, Effort::default()).is_none());
    // A glance names the card and reads nothing.
    let g = s.recognise_for(&p, GUIDE, Effort { glance: true, ..Default::default() }).unwrap();
    assert!(g.printings[0].name == "Drawn Card 7" && g.read.is_empty() && g.lang.is_none());
}

#[test]
fn badly_read_print_still_says_something() {
    let ix = index(300);
    let mut l = text::BottomLine::default();
    l.add(&["0I8/28O R".into(), "TST•EN SOMEONE".into()], true);
    assert_eq!(l.numbers, ["18"]);
    assert_eq!(l.lang.as_deref(), Some("en"));
    assert_eq!(l.any(&ix), Some(17));
    let mut old = text::BottomLine::default();
    old.add(&["& 1993-2003 Wizards of the Coast, Inc. 182/350".into()], false);
    assert_eq!((old.year, old.numbers), (Some(2003), vec!["182".to_string()]));

    let titles = text::Titles::new(&ix);
    assert_eq!(titles.find("Drawm Card 123").map(|t| t.0), Some(123));
    assert_eq!(titles.find("Something Else Entirely"), None);
    assert_eq!(text::printed_number("EXO-99"), "99");
    assert_eq!(text::printed_number("44★"), "44");
}
