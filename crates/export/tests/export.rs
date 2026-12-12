use std::path::{Path, PathBuf};

use lopdf::Document;
use tomecraft_core::imposition::{DuplexFlip, ImpositionOptions};
use tomecraft_export::{ExportOptions, Paper, export, page_sizes};

// Portrait cover, two 2-page spreads, portrait back cover.
const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../render/tests/fixtures/spreads.pdf");

fn out(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("export-tests");
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn opts(sheets: usize) -> ExportOptions {
    ExportOptions {
        imposition: ImpositionOptions { sheets_per_signature: sheets, ..Default::default() },
        ..Default::default()
    }
}

fn content_of(doc: &Document, page: u32) -> String {
    let id = doc.get_pages()[&page];
    String::from_utf8(doc.get_page_content(id)).unwrap()
}

#[test]
fn reads_displayed_page_sizes() {
    let sizes = page_sizes(Path::new(FIXTURE)).unwrap();
    assert_eq!(sizes.len(), 4);
    assert_eq!((sizes[1].width.round(), sizes[1].height.round()), (792.0, 612.0));
}

#[test]
fn writes_front_and_back_of_every_sheet() {
    let path = out("basic.pdf");
    let summary = export(Path::new(FIXTURE), None, &opts(1), &path).unwrap();

    // 6 book pages in 4-page signatures: 2 signatures, 2 blanks, 2 sheets.
    assert_eq!(summary.book_pages, 6);
    assert_eq!(summary.signatures, 2);
    assert_eq!(summary.sheets, 2);
    assert_eq!(summary.blanks, 2);
    assert_eq!(summary.output_pages, 4);

    let doc = Document::load(&path).unwrap();
    let pages = doc.get_pages();
    assert_eq!(pages.len(), 4);
    for id in pages.values() {
        let media = doc.get_dictionary(*id).unwrap().get(b"MediaBox").unwrap().as_array().unwrap();
        let wh: Vec<f32> = media.iter().map(|o| o.as_float().unwrap()).collect();
        assert_eq!(wh, vec![0.0, 0.0, 792.0, 612.0]);
    }

    // Sheet 1 front is book pages 4 | 1: the left half of the second spread
    // (pdf page 2) and the cover (pdf page 0).
    let front = content_of(&doc, 1);
    assert!(front.contains("/P2 Do") && front.contains("/P0 Do"), "{front}");
    // Its back is book pages 2 | 3: both halves of the first spread.
    let back = content_of(&doc, 2);
    assert_eq!(back.matches("/P1 Do").count(), 2, "{back}");
}

#[test]
fn split_choices_must_match_the_pdf() {
    let err = export(Path::new(FIXTURE), Some(&[true, false]), &opts(1), &out("bad.pdf")).unwrap_err();
    assert!(err.0.contains("2 pages"), "{err}");
}

#[test]
fn keeping_spreads_whole_gives_fewer_pages() {
    let s = export(Path::new(FIXTURE), Some(&[false; 4]), &opts(1), &out("whole.pdf")).unwrap();
    assert_eq!(s.book_pages, 4);
    assert_eq!(s.sheets, 1);
}

#[test]
fn long_edge_flip_turns_the_backs_and_marks_are_drawn() {
    let path = out("long-edge.pdf");
    let o = ExportOptions {
        imposition: ImpositionOptions { sheets_per_signature: 1, flip: DuplexFlip::LongEdge, ..Default::default() },
        paper: Paper::A4,
        creep_mm: 0.2,
        ..Default::default()
    };
    export(Path::new(FIXTURE), None, &o, &path).unwrap();
    let doc = Document::load(&path).unwrap();
    let back = content_of(&doc, 2);
    assert!(back.starts_with("q -1 0 0 -1 "), "{back}");
    let front = content_of(&doc, 1);
    assert!(front.contains(" l S"), "fold marks: {front}");
    assert!(front.contains("re f"), "collation mark: {front}");
}

#[test]
fn unused_source_pages_are_pruned() {
    let path = out("pruned.pdf");
    export(Path::new(FIXTURE), None, &opts(1), &path).unwrap();
    let doc = Document::load(&path).unwrap();
    let page_objects = doc
        .objects
        .values()
        .filter(|o| o.as_dict().ok().and_then(|d| d.get(b"Type").ok()).and_then(|t| t.as_name().ok()) == Some(b"Page"))
        .count();
    assert_eq!(page_objects, 4, "only the new sheet pages should remain");
}
