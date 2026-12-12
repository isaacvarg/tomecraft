//! Needs the pdfium library: run inside `nix develop`.

use tomecraft_core::layout::{Part, book_pages, default_choices};
use tomecraft_render::Renderer;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/spreads.pdf");

#[test]
fn opens_a_pdf_with_covers_and_spreads() {
    let r = Renderer::start().expect("pdfium should load (run inside nix develop)");
    let pdf = r.open(FIXTURE).unwrap();

    // Fixture: portrait cover, two spreads, portrait back cover.
    assert_eq!(pdf.page_sizes.len(), 4);
    assert_eq!(pdf.page_sizes[0].width.round(), 396.0);
    assert_eq!(pdf.page_sizes[1].width.round(), 792.0);

    let pages = book_pages(&default_choices(&pdf.page_sizes));
    assert_eq!(pages.len(), 6);
    assert_eq!(pages[1].part, Part::Left(0.5));
}

#[test]
fn renders_jpeg_thumbnails_at_the_requested_height() {
    let r = Renderer::start().unwrap();
    let pdf = r.open(FIXTURE).unwrap();
    let jpeg = r.thumbnail(pdf.doc_id, 1, 200).unwrap();
    assert_eq!(&jpeg[..3], &[0xFF, 0xD8, 0xFF], "should be a JPEG");
    let img = image::load_from_memory(&jpeg).unwrap();
    assert_eq!(img.height(), 200);
    assert_eq!(img.width(), 259); // 792x612 spread scaled to 200 px tall
}

#[test]
fn reopening_invalidates_old_thumbnails_and_bad_paths_error() {
    let r = Renderer::start().unwrap();
    let first = r.open(FIXTURE).unwrap();
    let second = r.open(FIXTURE).unwrap();
    assert_ne!(first.doc_id, second.doc_id);
    assert!(r.thumbnail(first.doc_id, 0, 100).is_err());
    assert!(r.thumbnail(second.doc_id, 9, 100).is_err());
    assert!(r.open("/nonexistent.pdf").is_err());
}
