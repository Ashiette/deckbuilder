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

/// A made-up card: black border, coloured frame, blobs for the art, a pale text box, lines of something like writing.
fn card(seed: u32) -> Rgb {
    let (w, h) = (300usize, 419usize);
    let mut r = dice(seed);
    let frame = [r() * 200.0 + 40.0, r() * 200.0 + 40.0, r() * 200.0 + 40.0];
    let blobs: Vec<[f32; 6]> = (0..9).map(|_| [r() * 300.0, 45.0 + r() * 185.0, 15.0 + r() * 55.0, r() * 255.0, r() * 255.0, r() * 255.0]).collect();
    let words: Vec<bool> = (0..4000).map(|_| r() < 0.55).collect();
    // Writing: rows of small strokes, a gap between the lines.
    let ink = |x: usize, y: usize, top: usize, line: usize| (y - top) % line < line * 6 / 10 && words[((y - top) / line * 137 + x / 2 + top * 7) % 4000] && (x / 2 + (y - top) / line * 5) % 11 > 1;
    let px = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| {
            let inside = |x0, y0, x1, y1| x >= x0 && x < x1 && y >= y0 && y < y1;
            let c = if inside(24, 46, 276, 230) {
                let near = blobs.iter().rev().find(|b| (x as f32 - b[0]).hypot(y as f32 - b[1]) < b[2]);
                near.map_or([90.0, 110.0, 130.0], |b| [b[3], b[4], b[5]])
            } else if inside(24, 22, 276, 42) || inside(24, 236, 276, 256) {
                let top = if y < 100 { 26 } else { 240 };
                let long = 90 + (seed as usize * 37) % 80;
                if y >= top && y < top + 14 && x > 30 && x < 30 + long && ink(x, y, top, 20) { [25.0, 22.0, 20.0] } else { frame.map(|v| v * 0.5 + 120.0) }
            } else if inside(24, 262, 276, 385) {
                if y > 270 && y < 270 + 13 * (3 + seed as usize % 6) && x > 32 && x < 262 && ink(x, y, 270, 13) { [40.0, 36.0, 34.0] } else { [225.0, 218.0, 205.0] }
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

/// Cards on a grey table, the last on top: (card, middle, height, turn in radians), in a picture 720 x 960.
fn table(cards: &[(&Rgb, [f32; 2], f32, f32)]) -> Rgb {
    let (w, h) = (720usize, 960usize);
    let px = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| {
            for (card, mid, tall, turn) in cards.iter().rev() {
                let (sin, cos) = turn.sin_cos();
                let (dx, dy) = (x as f32 - mid[0], y as f32 - mid[1]);
                let (u, v) = ((dx * cos + dy * sin) / tall * 88.0 / 63.0 + 0.5, (dy * cos - dx * sin) / tall + 0.5);
                if (0.0..1.0).contains(&u) && (0.0..1.0).contains(&v) {
                    return card.at(u * card.w as f32 - 0.5, v * card.h as f32 - 0.5).map(|c| (c * 0.8 + 12.0) as u8);
                }
            }
            [150, 146, 140]
        })
        .collect();
    Rgb { w, h, px }
}

/// One card in the middle.
fn photo(card: &Rgb, turn: f32) -> Rgb {
    table(&[(card, [360.0, 480.0], 780.0, turn)])
}

fn names(cards: &[khonsu_scan::Card]) -> Vec<String> {
    let mut n: Vec<String> = cards.iter().filter_map(|c| c.found.as_ref()).map(|f| f.printings[0].name.clone()).collect();
    n.sort();
    n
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
    let flat = |w: usize, h: usize, c: [u8; 3]| Rgb { w, h, px: vec![c; w * h] };
    assert!(s.scan(&flat(720, 960, [128; 3]), Effort::FULL).is_empty());
    assert!(s.scan(&flat(720, 960, [3; 3]), Effort::FULL).is_empty());
    assert!(s.scan(&flat(10, 10, [0; 3]), Effort::FULL).is_empty());
    // A sheet of paper and a black box, of a card's shape.
    let (paper, dark) = (flat(300, 419, [240; 3]), flat(300, 419, [20; 3]));
    let things = s.scan(&table(&[(&paper, [200.0, 300.0], 420.0, 0.1), (&dark, [500.0, 640.0], 420.0, -0.1)]), Effort::FULL);
    assert_eq!(names(&things), Vec::<String>::new());
    assert!(s.recognise(&photo(&card(999), 0.0), GUIDE).is_none());
}

/// Over many drawn cards, as the networks learned on real ones and a drawing now and then does not look like a card.
#[test]
fn cards_side_by_side_on_each_other_and_spilling_out() {
    let s = Scanner::new(index(60), READER).unwrap();
    let name = |i: u32| format!("Drawn Card {i}");
    let (mut apart, mut top, mut under, mut cut) = (0, 0, 0, 0);
    for k in 0..15 {
        let n: [u32; 4] = std::array::from_fn(|i| k * 4 + i as u32);
        let c = n.map(card);
        let side = names(&s.scan(&table(&[(&c[0], [180.0, 250.0], 400.0, 0.05), (&c[1], [530.0, 250.0], 400.0, -0.05), (&c[2], [180.0, 710.0], 400.0, 0.0), (&c[3], [530.0, 710.0], 400.0, 0.1)]), Effort::FULL));
        assert!(side.iter().all(|f| n.iter().any(|i| name(*i) == *f)), "a card that is not there: {side:?}");
        apart += side.len();
        // The first half under the second; the third is cut by the picture's edge.
        let piled = s.scan(&table(&[(&c[0], [300.0, 330.0], 520.0, 0.0), (&c[1], [420.0, 600.0], 520.0, 0.12), (&c[2], [640.0, 170.0], 440.0, 0.0)]), Effort::FULL);
        let there = names(&piled);
        assert!(there.iter().all(|f| n[..3].iter().any(|i| name(*i) == *f)), "a card that is not there: {there:?}");
        under += there.contains(&name(n[0])) as usize;
        top += there.contains(&name(n[1])) as usize;
        if let Some(out) = piled.iter().find(|c| c.found.as_ref().is_some_and(|f| f.printings[0].name == name(n[2]))) {
            cut += 1;
            assert!(out.corners[1][0] > 1.0 && out.shows < 0.9, "its right side is outside the picture");
        }
    }
    assert!(apart >= 57 && top >= 14 && under >= 13 && cut >= 5, "apart {apart}/60, top {top}/15, under {under}/15, cut {cut}/15");
}

#[test]
fn the_card_already_counted_is_only_checked() {
    let s = Scanner::new(index(20), READER).unwrap();
    let p = photo(&card(7), 0.0);
    let known = ["Drawn Card 7".to_string()];
    let all = s.scan(&p, Effort { known: &known, ..Default::default() });
    let f = all[0].found.as_ref().unwrap();
    assert!(f.read.is_empty() && f.printings.len() == 1);
    assert_eq!(uuid(&s.index.sides[7].id), f.printings[0].scryfall_id);
    // Nothing may be read: the card is still named by its picture.
    let g = s.scan(&p, Effort { read: 0, ..Default::default() });
    let g = g[0].found.as_ref().unwrap();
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
