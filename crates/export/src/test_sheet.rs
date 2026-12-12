//! A two-sheet calibration print for printing one side at a time.
//!
//! It goes through the printer exactly like a signature: a fronts file, then
//! the stack turned over by hand, then a backs file prepared with the chosen
//! [`ManualBacks`]. Each side says which side and which sheet it is, and has a
//! big arrow. When everything is right, side 2's arrow sits right behind side
//! 1's and points the same way, and each sheet says the same letter on both
//! sides. Two sheets, because one sheet can't show whether the backs need to
//! run in reverse order.

use std::path::{Path, PathBuf};

use lopdf::{Dictionary, Document, Object, Stream, dictionary};
use tomecraft_core::imposition::ManualBacks;

use crate::{Paper, PrintRun, Result, num, print_run_path, save, set_kids, upside_down};

const SHEETS: [&str; 2] = ["A", "B"];

/// Write the test sheet's fronts and backs files next to `out`, named like a
/// signature's (`test-1-fronts.pdf`, `test-2-backs.pdf`). Returns both paths in
/// printing order.
pub fn test_sheet(paper: Paper, backs: ManualBacks, out: &Path) -> Result<Vec<PathBuf>> {
    let (w, h) = paper.size();
    let fronts: Vec<String> = SHEETS.iter().map(|s| side_one(s, backs, w, h)).collect();
    let back_pages: Vec<String> = backs
        .sheet_order(SHEETS.len())
        .into_iter()
        .map(|k| {
            let page = side_two(SHEETS[k], w, h);
            if backs.rotate { format!("{}{page}Q\n", upside_down(w, h)) } else { page }
        })
        .collect();

    let files = vec![print_run_path(out, PrintRun::Fronts), print_run_path(out, PrintRun::Backs)];
    write_pdf(&fronts, (w, h), &files[0])?;
    write_pdf(&back_pages, (w, h), &files[1])?;
    Ok(files)
}

fn side_one(sheet: &str, backs: ManualBacks, w: f32, h: f32) -> String {
    let k = h / 612.0;
    let turn: [&str; 2] = if backs.rotate {
        ["Turn the stack over and put it back in the tray with the", "edge that came out first going in first again."]
    } else {
        ["Turn the stack over end to end and put it back in the tray,", "so the edge that came out first now goes in last."]
    };
    let mut ops = heading("SIDE 1", sheet, w, h);
    ops += &arrow(false, w, h);
    ops += &lines(
        &["When this side has printed, keep the sheets in order.", turn[0], turn[1], "Then print the backs file."],
        48.0 * k,
        h / 2.0 - 120.0 * k,
        k,
    );
    ops += &footer("Tomecraft test sheet \u{b7} fronts", k);
    ops
}

fn side_two(sheet: &str, w: f32, h: f32) -> String {
    let k = h / 612.0;
    let mut ops = heading("SIDE 2", sheet, w, h);
    ops += &arrow(true, w, h);
    ops += &lines(
        &[
            "This arrow should be right behind the one on side 1,",
            "pointing the same way: hold the sheet up to a light.",
            &format!("Both sides of this sheet should say sheet {sheet}."),
        ],
        48.0 * k,
        h / 2.0 - 120.0 * k,
        k,
    );
    ops += &footer("Tomecraft test sheet \u{b7} backs", k);
    ops
}

fn heading(side: &str, sheet: &str, _w: f32, h: f32) -> String {
    let k = h / 612.0;
    text(side, 80.0 * k, 48.0 * k, h - 110.0 * k) + &text(&format!("sheet {sheet}"), 40.0 * k, 52.0 * k, h - 160.0 * k)
}

/// A big arrow across the middle of the sheet, pointing at the left edge, or
/// with `right` at the right edge. Side 1's arrow points left and side 2's
/// right, so they land on the same spot when the sheet is turned like a page.
fn arrow(right: bool, w: f32, h: f32) -> String {
    let k = h / 612.0;
    let (tip, tail) = (36.0 * k, 0.62 * w);
    let (head, head_half, shaft_half) = (110.0 * k, 70.0 * k, 22.0 * k);
    let cy = h / 2.0;
    let x = |x: f32| if right { w - x } else { x };
    let points = [
        (tip, cy),
        (tip + head, cy + head_half),
        (tip + head, cy + shaft_half),
        (tail, cy + shaft_half),
        (tail, cy - shaft_half),
        (tip + head, cy - shaft_half),
        (tip + head, cy - head_half),
    ];
    let mut ops = String::from("q 0.15 g ");
    for (i, (px, py)) in points.iter().enumerate() {
        ops += &format!("{} {} {} ", num(x(*px)), num(*py), if i == 0 { "m" } else { "l" });
    }
    ops + "h f Q\n"
}

fn lines(text_lines: &[&str], x: f32, top: f32, k: f32) -> String {
    let size = 17.0 * k;
    text_lines.iter().enumerate().map(|(i, l)| text(l, size, x, top - i as f32 * size * 1.45)).collect()
}

fn footer(label: &str, k: f32) -> String {
    text(label, 11.0 * k, 48.0 * k, 28.0 * k)
}

fn text(s: &str, size: f32, x: f32, y: f32) -> String {
    format!("BT 0 g /F1 {} Tf {} {} Td ({}) Tj ET\n", num(size), num(x), num(y), escape(s))
}

/// A PDF string in WinAnsiEncoding (the test sheet only uses ASCII and a middle dot).
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '(' | ')' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\u{b7}' => out += "\\267",
            c if c.is_ascii() => out.push(c),
            _ => out.push('?'),
        }
    }
    out
}

fn write_pdf(pages: &[String], (w, h): (f32, f32), path: &Path) -> Result<()> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica-Bold",
        "Encoding" => "WinAnsiEncoding",
    });
    let kids = pages
        .iter()
        .map(|ops| {
            let content = doc.add_object(Stream::new(Dictionary::new(), ops.clone().into_bytes()));
            Object::Reference(doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "MediaBox" => vec![0.into(), 0.into(), w.into(), h.into()],
                "Contents" => content,
                "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
            }))
        })
        .collect();
    set_kids(&mut doc, pages_id, kids);
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog);
    doc.compress();
    save(&mut doc, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_pdf_string_characters() {
        assert_eq!(escape("a (b) \\ c \u{b7} d"), "a \\(b\\) \\\\ c \\267 d");
        assert_eq!(escape("é"), "?");
    }

    #[test]
    fn the_arrows_land_on_the_same_spot_when_turned_like_a_page() {
        // Turning a sheet over like a page maps x to w - x on the other side.
        let (w, h) = Paper::Letter.size();
        let left = arrow(false, w, h);
        let right = arrow(true, w, h);
        let xs = |ops: &str| -> Vec<f32> {
            let nums: Vec<f32> = ops.split(' ').filter_map(|t| t.parse().ok()).collect();
            nums[1..].chunks(2).map(|c| c[0]).collect()
        };
        let mirrored: Vec<f32> = xs(&left).iter().map(|x| w - x).collect();
        for (a, b) in mirrored.iter().zip(xs(&right)) {
            assert!((a - b).abs() < 0.01, "{left} / {right}");
        }
    }
}
