//! The proxy sheet: an A4 PDF with 9 cards per page (3 × 3) at 63 × 88 mm, 3 mm apart, and thin
//! cut marks in the margins along every card edge. Written by hand (a PDF is a short list of numbered objects), so no PDF library
//! is needed.
//!
//! - Card images are Scryfall's PNGs, placed whole and unaltered at card size. Their transparent
//!   rounded corners stay transparent (a soft mask), so they print as white.
//! - Copy tokens are drawn in the app's own frame with vector shapes and the PDF's built-in
//!   Helvetica fonts (no font file needed; text is limited to Western European characters).

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::Write as _;

const MM: f64 = 72.0 / 25.4;
const PAGE_W: f64 = 210.0 * MM;
const PAGE_H: f64 = 297.0 * MM;
const CARD_W: f64 = 63.0 * MM;
const CARD_H: f64 = 88.0 * MM;
/// Space between cards, so each one can be cut on its own.
const GAP: f64 = 3.0 * MM;
pub const PER_PAGE: usize = 9;

/// One card position on the sheet.
pub enum Cell {
    /// A card picture (PNG). `key` identifies the picture, so repeats are stored once.
    Image { key: String, png: std::sync::Arc<Vec<u8>> },
    /// A copy token drawn in the app's frame.
    Frame(Box<TokenFrame>),
}

pub struct TokenFrame {
    pub name: String,
    /// "{2}{B}{B}", or empty.
    pub mana_cost: String,
    pub type_line: String,
    pub text: String,
    /// "2/2", or empty when the card has none.
    pub pt: String,
    /// Colour letters, e.g. "BR"; empty = colourless.
    pub colors: String,
    pub artist: Option<String>,
    /// The card's art crop (JPEG) and its key, when available.
    pub art: Option<(String, std::sync::Arc<Vec<u8>>)>,
}

// ---------- Low-level PDF ----------

struct Pdf {
    out: Vec<u8>,
    offsets: Vec<usize>, // index = object number - 1; 0 = not written yet
}

impl Pdf {
    fn new() -> Self {
        let mut out = Vec::new();
        out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
        Pdf { out, offsets: Vec::new() }
    }
    fn reserve(&mut self) -> usize {
        self.offsets.push(0);
        self.offsets.len()
    }
    fn obj(&mut self, n: usize, dict: &str, stream: Option<&[u8]>) {
        self.offsets[n - 1] = self.out.len();
        let _ = write!(self.out, "{n} 0 obj\n{dict}");
        if let Some(data) = stream {
            self.out.extend_from_slice(b"\nstream\n");
            self.out.extend_from_slice(data);
            self.out.extend_from_slice(b"\nendstream");
        }
        self.out.extend_from_slice(b"\nendobj\n");
    }
    fn add(&mut self, dict: &str, stream: Option<&[u8]>) -> usize {
        let n = self.reserve();
        self.obj(n, dict, stream);
        n
    }
    fn finish(mut self, root: usize) -> Vec<u8> {
        let xref = self.out.len();
        let _ = write!(self.out, "xref\n0 {}\n0000000000 65535 f \n", self.offsets.len() + 1);
        for off in &self.offsets {
            let _ = write!(self.out, "{off:010} 00000 n \n");
        }
        let _ = write!(self.out, "trailer\n<< /Size {} /Root {root} 0 R >>\nstartxref\n{xref}\n%%EOF\n", self.offsets.len() + 1);
        self.out
    }
}

fn deflate(data: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(data).expect("writing to memory");
    e.finish().expect("writing to memory")
}

/// Adds a PNG as an image object (with a soft mask for its transparency). Returns its number.
fn add_png(pdf: &mut Pdf, png_bytes: &[u8]) -> Result<usize, String> {
    let mut decoder = png::Decoder::new(png_bytes);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| format!("unreadable PNG: {e}"))?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(|e| format!("unreadable PNG: {e}"))?;
    let (w, h) = (info.width as usize, info.height as usize);
    let px = &buf[..info.buffer_size()];
    let (channels, has_alpha, gray) = match info.color_type {
        png::ColorType::Rgb => (3, false, false),
        png::ColorType::Rgba => (4, true, false),
        png::ColorType::Grayscale => (1, false, true),
        png::ColorType::GrayscaleAlpha => (2, true, true),
        png::ColorType::Indexed => return Err("unexpected indexed PNG".into()),
    };
    let colour_n = if gray { 1 } else { 3 };
    let mut colour = Vec::with_capacity(w * h * colour_n);
    let mut alpha = Vec::with_capacity(if has_alpha { w * h } else { 0 });
    for p in px.chunks_exact(channels) {
        colour.extend_from_slice(&p[..colour_n]);
        if has_alpha {
            alpha.push(p[channels - 1]);
        }
    }
    let space = if gray { "/DeviceGray" } else { "/DeviceRGB" };
    let smask = if has_alpha && alpha.iter().any(|&a| a != 255) {
        let data = deflate(&alpha);
        let n = pdf.add(
            &format!(
                "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>",
                data.len()
            ),
            Some(&data),
        );
        format!(" /SMask {n} 0 R")
    } else {
        String::new()
    };
    let data = deflate(&colour);
    Ok(pdf.add(
        &format!(
            "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace {space} /BitsPerComponent 8 /Filter /FlateDecode{smask} /Length {} >>",
            data.len()
        ),
        Some(&data),
    ))
}

/// Width, height and number of colour components of a JPEG, read from its frame header.
fn jpeg_info(b: &[u8]) -> Option<(u32, u32, u8)> {
    let mut i = 2;
    while i + 9 < b.len() {
        if b[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = b[i + 1];
        let len = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        if matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) {
            let h = u16::from_be_bytes([b[i + 5], b[i + 6]]) as u32;
            let w = u16::from_be_bytes([b[i + 7], b[i + 8]]) as u32;
            return Some((w, h, b[i + 9]));
        }
        i += 2 + len;
    }
    None
}

/// Adds a JPEG as it is (PDF reads JPEG directly). Returns its number and size in pixels.
fn add_jpeg(pdf: &mut Pdf, jpg: &[u8]) -> Option<(usize, u32, u32)> {
    let (w, h, comps) = jpeg_info(jpg)?;
    let space = match comps {
        1 => "/DeviceGray",
        3 => "/DeviceRGB",
        _ => return None,
    };
    let n = pdf.add(
        &format!(
            "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace {space} /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>",
            jpg.len()
        ),
        Some(jpg),
    );
    Some((n, w, h))
}

// ---------- Text with the built-in Helvetica ----------

/// Character widths (thousandths of the font size) for codes 32–126.
const HELV: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556,
    556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556,
    556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];
const HELV_BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556,
    556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611,
    611, 278, 278, 556, 278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];

/// A character in the PDF's Western European encoding (WinAnsi); '?' when it has none.
fn win_ansi(c: char) -> u8 {
    match c {
        ' '..='~' => c as u8,
        '\u{A0}'..='\u{FF}' => c as u32 as u8,
        '\u{2212}' => b'-',
        '€' => 0x80,
        '‚' => 0x82,
        '„' => 0x84,
        '…' => 0x85,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '•' => 0x95,
        '–' => 0x96,
        '—' => 0x97,
        '™' => 0x99,
        'Œ' => 0x8C,
        'œ' => 0x9C,
        'Š' => 0x8A,
        'š' => 0x9A,
        'Ÿ' => 0x9F,
        _ => b'?',
    }
}

fn char_width(code: u8, bold: bool) -> f64 {
    let table = if bold { &HELV_BOLD } else { &HELV };
    let w = match code {
        32..=126 => table[(code - 32) as usize],
        0x85 | 0x97 => 1000,
        0x91 | 0x92 => if bold { 278 } else { 222 },
        0x93 | 0x94 => if bold { 500 } else { 333 },
        0x95 => 350,
        0xC0..=0xC6 | 0xC8..=0xCB | 0xD1..=0xD6 | 0xD9..=0xDD => 722,
        0xE0..=0xE6 | 0xE8..=0xEB | 0xF1..=0xF6 | 0xF9..=0xFD => 556,
        0xEC..=0xEF => 278,
        _ => 556,
    };
    w as f64 / 1000.0
}

fn text_width(s: &str, size: f64, bold: bool) -> f64 {
    s.chars().map(|c| char_width(win_ansi(c), bold)).sum::<f64>() * size
}

/// A text string as PDF hex, in WinAnsi.
fn hex(s: &str) -> String {
    let mut out = String::from("<");
    for c in s.chars() {
        let _ = write!(out, "{:02X}", win_ansi(c));
    }
    out.push('>');
    out
}

/// Splits text into lines no wider than `width` (paragraphs kept).
fn wrap(text: &str, size: f64, width: f64) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if text_width(&candidate, size, false) <= width || line.is_empty() {
                line = candidate;
            } else {
                lines.push(std::mem::take(&mut line));
                line = word.to_string();
            }
        }
        lines.push(line);
    }
    lines
}

// ---------- Drawing ----------

fn rgb(hex: u32) -> (f64, f64, f64) {
    (((hex >> 16) & 255) as f64 / 255.0, ((hex >> 8) & 255) as f64 / 255.0, (hex & 255) as f64 / 255.0)
}

fn fill(s: &mut String, colour: u32) {
    let (r, g, b) = rgb(colour);
    let _ = write!(s, "{r:.3} {g:.3} {b:.3} rg ");
}

fn rect(s: &mut String, x: f64, y: f64, w: f64, h: f64, colour: u32, stroke: bool) {
    fill(s, colour);
    let _ = writeln!(s, "{x:.2} {y:.2} {w:.2} {h:.2} re {}", if stroke { "B" } else { "f" });
}

fn text(s: &mut String, x: f64, y: f64, size: f64, bold: bool, colour: u32, t: &str) {
    fill(s, colour);
    let _ = writeln!(s, "BT /{} {size:.2} Tf {x:.2} {y:.2} Td {} Tj ET", if bold { "F2" } else { "F1" }, hex(t));
}

/// The frame's background colour from the card's colours (two or more = gold).
fn frame_colour(colors: &str) -> u32 {
    match colors {
        "W" => 0xF4F0D9,
        "U" => 0xBFD6EA,
        "B" => 0xB8B0AA,
        "R" => 0xE8A68A,
        "G" => 0xA9C8A0,
        "" => 0xCDC8C3,
        _ => 0xE3CB86,
    }
}

fn symbol_colour(sym: &str) -> u32 {
    match sym {
        "W" => 0xF8F4DC,
        "U" => 0xA8CDEB,
        "B" => 0xB5ACA8,
        "R" => 0xEFA184,
        "G" => 0x9CCCA8,
        _ if sym.contains('/') => 0xE3CB86,
        _ => 0xD3CFCB,
    }
}

/// Draws a filled circle (four Bézier curves).
fn circle(s: &mut String, cx: f64, cy: f64, r: f64, colour: u32) {
    let k = 0.5523 * r;
    fill(s, colour);
    let _ = writeln!(
        s,
        "{:.2} {cy:.2} m {:.2} {:.2} {:.2} {:.2} {cx:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {cy:.2} c {:.2} {:.2} {:.2} {:.2} {cx:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {cy:.2} c B",
        cx + r,
        cx + r, cy + k, cx + k, cy + r, cy + r,
        cx - k, cy + r, cx - r, cy + k, cx - r,
        cx - r, cy - k, cx - k, cy - r, cy - r,
        cx + k, cy - r, cx + r, cy - k, cx + r
    );
}

/// Draws a copy token in a cell whose bottom-left corner is (x0, y0). `art` = image name and size.
fn draw_frame(s: &mut String, f: &TokenFrame, x0: f64, y0: f64, art: Option<(&str, u32, u32)>) {
    let top = y0 + CARD_H;
    let at = |mm_from_top: f64| top - mm_from_top * MM;
    let left = x0 + 4.0 * MM;
    let width = CARD_W - 8.0 * MM;
    let _ = writeln!(s, "q 0.4 w 0 0 0 RG");
    // Black border, then the coloured frame.
    rect(s, x0, y0, CARD_W, CARD_H, 0x111111, false);
    rect(s, x0 + 2.5 * MM, y0 + 2.5 * MM, CARD_W - 5.0 * MM, CARD_H - 5.0 * MM, frame_colour(&f.colors), false);

    // Name bar, with the mana cost on the right.
    rect(s, left, at(10.0), width, 6.0 * MM, 0xF3EFE7, true);
    let symbols: Vec<String> = f.mana_cost.split('}').filter_map(|p| p.strip_prefix('{')).map(String::from).collect();
    let r = 1.65 * MM;
    let mut cost_w = 0.0;
    for (i, sym) in symbols.iter().rev().enumerate() {
        let cx = left + width - 1.0 * MM - r - i as f64 * (2.0 * r + 0.5 * MM);
        let cy = at(7.0);
        circle(s, cx, cy, r, symbol_colour(sym));
        let size = if sym.len() > 1 { 3.6 } else { 6.0 };
        text(s, cx - text_width(sym, size, true) / 2.0, cy - size * 0.35, size, true, 0x111111, sym);
        cost_w += 2.0 * r + 0.5 * MM;
    }
    let mut size: f64 = 8.5;
    let room = width - 2.5 * MM - cost_w;
    while size > 5.0 && text_width(&f.name, size, true) > room {
        size -= 0.25;
    }
    text(s, left + 1.2 * MM, at(8.2), size, true, 0x111111, &f.name);

    // Art: the whole art crop, fitted into its box without cropping.
    let (art_top, art_h) = (11.0, 40.0);
    rect(s, left, at(art_top + art_h), width, art_h * MM, 0x222222, false);
    if let Some((name, pw, ph)) = art {
        let box_w = width;
        let box_h = art_h * MM;
        let scale = (box_w / pw as f64).min(box_h / ph as f64);
        let (w, h) = (pw as f64 * scale, ph as f64 * scale);
        let x = left + (box_w - w) / 2.0;
        let y = at(art_top + art_h) + (box_h - h) / 2.0;
        let _ = writeln!(s, "q {w:.2} 0 0 {h:.2} {x:.2} {y:.2} cm /{name} Do Q");
    }

    // Type line.
    rect(s, left, at(57.0), width, 5.0 * MM, 0xF3EFE7, true);
    let mut size: f64 = 7.0;
    while size > 4.5 && text_width(&f.type_line, size, true) > width - 2.4 * MM {
        size -= 0.25;
    }
    text(s, left + 1.2 * MM, at(55.4), size, true, 0x111111, &f.type_line);

    // Rules text, shrunk until it fits.
    let (box_top, box_bottom) = (58.0, 80.5);
    rect(s, left, at(box_bottom), width, (box_bottom - box_top) * MM, 0xFBF8F2, true);
    let inner_w = width - 2.4 * MM;
    // The power/toughness box covers the bottom-right corner: keep the text above it.
    let room_h = (box_bottom - box_top - 2.0 - if f.pt.is_empty() { 0.0 } else { 3.6 }) * MM;
    let mut size: f64 = 8.0;
    let mut lines = wrap(&f.text, size, inner_w);
    while size > 4.0 && lines.len() as f64 * size * 1.18 > room_h {
        size -= 0.25;
        lines = wrap(&f.text, size, inner_w);
    }
    let mut y = at(box_top + 1.0) - size;
    for line in &lines {
        text(s, left + 1.2 * MM, y, size, false, 0x111111, line);
        y -= size * 1.18;
    }

    // Power/toughness box over the bottom-right corner of the text box.
    if !f.pt.is_empty() {
        let (bw, bh) = (12.0 * MM, 5.5 * MM);
        let bx = left + width - bw + 1.0 * MM;
        rect(s, bx, at(84.0), bw, bh, 0xF3EFE7, true);
        let size = 9.0;
        text(s, bx + (bw - text_width(&f.pt, size, true)) / 2.0, at(84.0) + 1.6 * MM, size, true, 0x111111, &f.pt);
    }

    // Artist credit.
    if let Some(a) = &f.artist {
        text(s, left, at(83.6), 5.0, false, 0x111111, &format!("Illus. {a}"));
    }
    let _ = writeln!(s, "Q");
}

/// Short lines in the margins along every card edge (two per gap between cards).
fn cut_marks(s: &mut String, x0: f64, y0: f64) {
    let (gap, len) = (1.0 * MM, 5.0 * MM);
    let grid_w = 3.0 * CARD_W + 2.0 * GAP;
    let grid_h = 3.0 * CARD_H + 2.0 * GAP;
    let _ = writeln!(s, "q 0.25 w 0 0 0 RG");
    for i in 0..3 {
        for x in [x0 + i as f64 * (CARD_W + GAP), x0 + i as f64 * (CARD_W + GAP) + CARD_W] {
            let _ = writeln!(s, "{x:.2} {:.2} m {x:.2} {:.2} l S", y0 + grid_h + gap, y0 + grid_h + gap + len);
            let _ = writeln!(s, "{x:.2} {:.2} m {x:.2} {:.2} l S", y0 - gap, y0 - gap - len);
        }
        for y in [y0 + i as f64 * (CARD_H + GAP), y0 + i as f64 * (CARD_H + GAP) + CARD_H] {
            let _ = writeln!(s, "{:.2} {y:.2} m {:.2} {y:.2} l S", x0 - gap, x0 - gap - len);
            let _ = writeln!(s, "{:.2} {y:.2} m {:.2} {y:.2} l S", x0 + grid_w + gap, x0 + grid_w + gap + len);
        }
    }
    let _ = writeln!(s, "Q");
}

/// Builds the whole PDF.
pub fn build(cells: &[Cell]) -> Result<Vec<u8>, String> {
    let mut pdf = Pdf::new();
    let catalog = pdf.reserve();
    let pages = pdf.reserve();
    let f1 = pdf.add("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>", None);
    let f2 = pdf.add("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>", None);

    // Each distinct picture once: key → (object number, width, height).
    let mut images: HashMap<String, (usize, u32, u32)> = HashMap::new();
    let mut kids = Vec::new();
    let x0 = (PAGE_W - 3.0 * CARD_W - 2.0 * GAP) / 2.0;
    let y0 = (PAGE_H - 3.0 * CARD_H - 2.0 * GAP) / 2.0;

    for page in cells.chunks(PER_PAGE) {
        let mut content = String::new();
        let mut used: Vec<usize> = Vec::new();
        for (i, cell) in page.iter().enumerate() {
            let (col, row) = (i % 3, i / 3);
            let x = x0 + col as f64 * (CARD_W + GAP);
            let y = y0 + (2 - row) as f64 * (CARD_H + GAP);
            match cell {
                Cell::Image { key, png } => {
                    let n = match images.get(key) {
                        Some(&(n, _, _)) => n,
                        None => {
                            let n = add_png(&mut pdf, png)?;
                            images.insert(key.clone(), (n, 0, 0));
                            n
                        }
                    };
                    used.push(n);
                    let _ = writeln!(content, "q {CARD_W:.3} 0 0 {CARD_H:.3} {x:.3} {y:.3} cm /Im{n} Do Q");
                }
                Cell::Frame(f) => {
                    let art = match &f.art {
                        Some((key, jpg)) => match images.get(key) {
                            Some(&(n, w, h)) => Some((n, w, h)),
                            None => add_jpeg(&mut pdf, jpg).inspect(|&v| {
                                images.insert(key.clone(), v);
                            }),
                        },
                        None => None,
                    };
                    if let Some((n, _, _)) = art {
                        used.push(n);
                    }
                    let name = art.map(|(n, _, _)| format!("Im{n}"));
                    draw_frame(&mut content, f, x, y, name.as_deref().zip(art.map(|(_, w, h)| (w, h))).map(|(n, (w, h))| (n, w, h)));
                }
            }
        }
        cut_marks(&mut content, x0, y0);
        used.sort();
        used.dedup();
        let xobjects: String = used.iter().map(|n| format!("/Im{n} {n} 0 R ")).collect();
        let data = deflate(content.as_bytes());
        let c = pdf.add(&format!("<< /Filter /FlateDecode /Length {} >>", data.len()), Some(&data));
        let p = pdf.add(
            &format!(
                "<< /Type /Page /Parent {pages} 0 R /MediaBox [0 0 {PAGE_W:.3} {PAGE_H:.3}] /Contents {c} 0 R /Resources << /Font << /F1 {f1} 0 R /F2 {f2} 0 R >> /XObject << {xobjects}>> >> >>"
            ),
            None,
        );
        kids.push(p);
    }
    let kids_s: String = kids.iter().map(|k| format!("{k} 0 R ")).collect();
    pdf.obj(pages, &format!("<< /Type /Pages /Kids [{kids_s}] /Count {} >>", kids.len()), None);
    pdf.obj(catalog, &format!("<< /Type /Catalog /Pages {pages} 0 R >>"), None);
    Ok(pdf.finish(catalog))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::Arc;

    /// A small RGBA PNG with transparent corners, like Scryfall's.
    pub fn sample_png(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, w, h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut wr = enc.write_header().unwrap();
            let mut data = Vec::new();
            for y in 0..h {
                for x in 0..w {
                    let corner = (x < 3 || x >= w - 3) && (y < 3 || y >= h - 3);
                    data.extend_from_slice(&[(x * 255 / w) as u8, (y * 255 / h) as u8, 120, if corner { 0 } else { 255 }]);
                }
            }
            wr.write_image_data(&data).unwrap();
        }
        out
    }

    #[test]
    fn sheet() {
        let png = Arc::new(sample_png(75, 104));
        let mut cells: Vec<Cell> = (0..10).map(|_| Cell::Image { key: "a".into(), png: png.clone() }).collect();
        cells.insert(
            1,
            Cell::Frame(Box::new(TokenFrame {
                name: "Sheoldred, Whispering One".into(),
                mana_cost: "{5}{B}{B}".into(),
                type_line: "Token Creature — Zombie Phyrexian Praetor".into(),
                text: "Swampwalk\nAt the beginning of your upkeep, return target creature card from your graveyard to the battlefield.\nAt the beginning of each opponent’s upkeep, that player sacrifices a creature.".into(),
                pt: "2/2".into(),
                colors: "B".into(),
                artist: Some("Jana Schirmer & Johannes Voss".into()),
                art: None,
            })),
        );
        let pdf = build(&cells).unwrap();
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("/Count 2"), "11 cells = 2 pages");
        assert_eq!(text.matches("/SMask").count(), 1, "the repeated picture is stored once, with its mask");
        assert!(text.trim_end().ends_with("%%EOF"));
    }

    #[test]
    fn text_helpers() {
        assert_eq!(hex("A—é"), "<4197E9>");
        assert!((text_width("Hi", 10.0, false) - 9.44).abs() < 0.01);
        let lines = wrap("one two three four five six", 8.0, 40.0);
        assert!(lines.len() > 1 && lines.iter().all(|l| text_width(l, 8.0, false) <= 40.0));
        assert_eq!(wrap("a\nb", 8.0, 100.0), vec!["a", "b"]);
    }

    /// Renders a sheet from real Scryfall files in $PDF_SAMPLE_DIR (sol.png, art.jpg), to look at.
    #[test]
    #[ignore = "needs sample files"]
    fn real_sample() {
        let dir = std::path::PathBuf::from(std::env::var("PDF_SAMPLE_DIR").unwrap());
        let png = Arc::new(std::fs::read(dir.join("sol.png")).unwrap());
        let art = Arc::new(std::fs::read(dir.join("art.jpg")).unwrap());
        let frame = || {
            Cell::Frame(Box::new(TokenFrame {
                name: "Sheoldred, Whispering One".into(),
                mana_cost: "{5}{B}{B}".into(),
                type_line: "Token Creature — Zombie Phyrexian Praetor".into(),
                text: "Swampwalk (This creature can’t be blocked as long as defending player controls a Swamp.)\nAt the beginning of your upkeep, return target creature card from your graveyard to the battlefield.\nAt the beginning of each opponent’s upkeep, that player sacrifices a creature of their choice.".into(),
                pt: "2/2".into(),
                colors: "B".into(),
                artist: Some("Jana Schirmer & Johannes Voss".into()),
                art: Some(("art".into(), art.clone())),
            }))
        };
        let mut cells = vec![frame()];
        for _ in 0..7 {
            cells.push(Cell::Image { key: "sol".into(), png: png.clone() });
        }
        cells.push(frame());
        std::fs::write(dir.join("sheet.pdf"), build(&cells).unwrap()).unwrap();
    }
}
