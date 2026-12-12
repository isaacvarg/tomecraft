use std::path::{Path, PathBuf};

use lopdf::Document;
use tomecraft_core::{
    imposition::{DuplexFlip, ImpositionOptions, ManualBacks, Printing},
    layout::PageChoice,
};
use tomecraft_export::{
    ExportOptions, Paper, PrintRun, export, page_sizes, print_run_path, signature_path, test_sheet,
};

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

fn page(pdf_page: usize, split: Option<f32>) -> PageChoice {
    PageChoice { pdf_page, split }
}

/// The clipping rectangles drawn on an output page, in order: `[x, y, w, h]`.
fn clips(content: &str) -> Vec<[f32; 4]> {
    content
        .lines()
        .filter_map(|l| {
            let rect = l.strip_prefix("q ")?.split_once(" re W n")?.0;
            let nums: Vec<f32> = rect.split(' ').map(|n| n.parse().unwrap()).collect();
            nums.try_into().ok()
        })
        .collect()
}

#[test]
fn the_layout_must_match_the_pdf() {
    let err = export(Path::new(FIXTURE), Some(&[page(0, None), page(1, None)]), &opts(1), &out("bad.pdf")).unwrap_err();
    assert!(err.0.contains("2 pages"), "{err}");
    let twice = [page(0, None), page(1, None), page(1, None), page(3, None)];
    let err = export(Path::new(FIXTURE), Some(&twice), &opts(1), &out("bad.pdf")).unwrap_err();
    assert!(err.0.contains("more than once"), "{err}");
}

#[test]
fn keeping_spreads_whole_gives_fewer_pages() {
    let whole: Vec<_> = (0..4).map(|i| page(i, None)).collect();
    let s = export(Path::new(FIXTURE), Some(&whole), &opts(1), &out("whole.pdf")).unwrap();
    assert_eq!(s.book_pages, 4);
    assert_eq!(s.sheets, 1);
}

#[test]
fn pages_are_written_in_the_chosen_order() {
    // Back cover first, then the cover, then the spreads kept whole:
    // book pages 1..4 are pdf pages 3, 0, 1, 2. One sheet: front 4 | 1, back 2 | 3.
    let order = [page(3, None), page(0, None), page(1, None), page(2, None)];
    let path = out("reordered.pdf");
    export(Path::new(FIXTURE), Some(&order), &opts(1), &path).unwrap();
    let doc = Document::load(&path).unwrap();
    let front = content_of(&doc, 1);
    let (p2, p3) = (front.find("/P2 Do").unwrap(), front.find("/P3 Do").unwrap());
    assert!(p2 < p3, "book page 4 (pdf 2) on the left, page 1 (pdf 3) on the right: {front}");
    let back = content_of(&doc, 2);
    let (p0, p1) = (back.find("/P0 Do").unwrap(), back.find("/P1 Do").unwrap());
    assert!(p0 < p1, "book page 2 (pdf 0) on the left, page 3 (pdf 1) on the right: {back}");
}

#[test]
fn an_off_centre_cut_crops_each_half_at_that_point() {
    // Only the first spread is split, at 40% of its width; the rest stay whole.
    // Its halves are book pages 2 and 3: find them as the two draws of /P1.
    let layout = [page(0, None), page(1, Some(0.4)), page(2, None), page(3, None)];
    let path = out("off-centre.pdf");
    let s = export(Path::new(FIXTURE), Some(&layout), &opts(2), &path).unwrap();
    assert_eq!(s.book_pages, 5);
    let doc = Document::load(&path).unwrap();
    let halves: Vec<[f32; 4]> = (1..=s.output_pages as u32)
        .flat_map(|n| {
            let c = content_of(&doc, n);
            c.lines().filter(|l| l.contains("/P1 Do")).flat_map(clips).collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(halves.len(), 2, "both halves of the spread are drawn");
    // Letter sheet: each half-slot is 396 x 612. The spread is 792 x 612, so
    // fitting by its wider half (60% = 475.2 pt) gives a scale of 396/475.2.
    let scale = 396.0 / (0.6 * 792.0);
    let mut widths: Vec<f32> = halves.iter().map(|c| c[2]).collect();
    widths.sort_by(f32::total_cmp);
    assert!((widths[0] - 0.4 * 792.0 * scale).abs() < 0.01, "{widths:?}");
    assert!((widths[1] - 0.6 * 792.0 * scale).abs() < 0.01, "{widths:?}");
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

/// A folder of its own, emptied first, for tests that write several files.
fn out_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("export-tests").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn page_contents(path: &Path) -> Vec<String> {
    let doc = Document::load(path).unwrap();
    (1..=doc.get_pages().len() as u32).map(|n| content_of(&doc, n)).collect()
}

#[test]
fn single_file_is_the_default() {
    let path = out("single.pdf");
    let s = export(Path::new(FIXTURE), None, &opts(1), &path).unwrap();
    assert_eq!(s.files, vec![path]);
}

#[test]
fn per_signature_writes_one_file_per_signature() {
    // Spreads split: 6 book pages in 1-sheet signatures, so 2 signatures of
    // one sheet (2 pdf pages) each.
    let dir = out_dir("per-signature");
    let path = dir.join("tome-booklet.pdf");
    let o = ExportOptions { per_signature: true, ..opts(1) };
    let s = export(Path::new(FIXTURE), None, &o, &path).unwrap();

    assert_eq!(s.signatures, 2);
    assert_eq!(s.files.len(), 2);
    assert_eq!(s.files, vec![dir.join("tome-booklet-sig01.pdf"), dir.join("tome-booklet-sig02.pdf")]);
    assert!(!path.exists(), "no combined file is written");
    let mut on_disk: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    on_disk.sort();
    assert_eq!(on_disk, s.files, "only the signature files, sorting in order");

    for f in &s.files {
        let doc = Document::load(f).unwrap();
        assert_eq!(doc.get_pages().len(), 2, "{}: one sheet, front and back", f.display());
    }
}

#[test]
fn per_signature_pages_match_the_combined_export() {
    // Every spread split: 8 book pages. One sheet per signature gives two
    // signatures (different collation marks); two sheets gives one signature
    // whose inner sheet is shifted by creep.
    let layout: Vec<_> = (0..4).map(|i| page(i, Some(0.5))).collect();
    for (sheets, files) in [(1, 2), (2, 1)] {
        let o = ExportOptions { creep_mm: 0.2, ..opts(sheets) };
        let combined = out(&format!("combined-{sheets}.pdf"));
        export(Path::new(FIXTURE), Some(&layout), &o, &combined).unwrap();
        let combined = page_contents(&combined);

        let dir = out_dir(&format!("matches-combined-{sheets}"));
        let o = ExportOptions { per_signature: true, ..o };
        let s = export(Path::new(FIXTURE), Some(&layout), &o, &dir.join("b.pdf")).unwrap();
        assert_eq!(s.files.len(), files, "{sheets} sheets per signature");
        let split: Vec<String> = s.files.iter().flat_map(|f| page_contents(f)).collect();
        assert_eq!(split, combined, "{sheets} sheets per signature");
        assert_eq!(s.output_pages, combined.len());
    }
}

#[test]
fn signature_names_sort_in_order() {
    let out = Path::new("/books/tome.pdf");
    assert_eq!(signature_path(out, 0, 3), Path::new("/books/tome-sig01.pdf"));
    let names: Vec<String> =
        (0..120).map(|i| signature_path(out, i, 120).file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(names[0], "tome-sig001.pdf");
    assert_eq!(names[119], "tome-sig120.pdf");
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(sorted, names);
}

#[test]
fn never_overwrites_the_book() {
    let dir = out_dir("no-overwrite");
    let book = dir.join("book-sig01.pdf");
    std::fs::copy(FIXTURE, &book).unwrap();
    let o = ExportOptions { per_signature: true, ..opts(1) };
    let err = export(&book, None, &o, &dir.join("book.pdf")).unwrap_err();
    assert!(err.0.contains("the book itself"), "{err}");
    let err = export(&book, None, &opts(1), &book).unwrap_err();
    assert!(err.0.contains("the book itself"), "{err}");
}

fn one_side_at_a_time(sheets: usize, reverse: bool, rotate: bool) -> ExportOptions {
    ExportOptions {
        imposition: ImpositionOptions {
            sheets_per_signature: sheets,
            printing: Printing::OneSideAtATime,
            backs: ManualBacks { reverse, rotate },
            ..Default::default()
        },
        creep_mm: 0.2,
        ..Default::default()
    }
}

fn file_names(files: &[PathBuf]) -> Vec<String> {
    files.iter().map(|f| f.file_name().unwrap().to_string_lossy().into_owned()).collect()
}

#[test]
fn one_side_at_a_time_writes_fronts_then_backs_for_each_signature() {
    // Spreads split: 6 book pages in 1-sheet signatures, so 2 signatures.
    let dir = out_dir("manual-names");
    let path = dir.join("book.pdf");
    let s = export(Path::new(FIXTURE), None, &one_side_at_a_time(1, false, true), &path).unwrap();
    assert_eq!(
        file_names(&s.files),
        ["book-sig01-1-fronts.pdf", "book-sig01-2-backs.pdf", "book-sig02-1-fronts.pdf", "book-sig02-2-backs.pdf"]
    );
    assert!(!path.exists(), "no combined file is written");
    let mut on_disk: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    on_disk.sort();
    assert_eq!(on_disk, s.files, "only the run files, sorting in printing order");
    assert_eq!(s.output_pages, 4);
}

#[test]
fn one_side_at_a_time_ignores_the_one_file_setting() {
    let dir = out_dir("manual-per-signature");
    for per_signature in [false, true] {
        let o = ExportOptions { per_signature, ..one_side_at_a_time(1, false, true) };
        let s = export(Path::new(FIXTURE), None, &o, &dir.join("book.pdf")).unwrap();
        assert_eq!(s.files.len(), 4, "per_signature: {per_signature}");
    }
}

#[test]
fn each_run_file_has_one_page_per_sheet() {
    // Every spread split: 8 book pages; 2 sheets per signature makes one
    // signature of 2 sheets, 1 sheet per signature makes two of one sheet.
    let layout: Vec<_> = (0..4).map(|i| page(i, Some(0.5))).collect();
    for (sheets, files) in [(2, 2), (1, 4)] {
        let dir = out_dir(&format!("manual-pages-{sheets}"));
        let s = export(Path::new(FIXTURE), Some(&layout), &one_side_at_a_time(sheets, true, true), &dir.join("b.pdf"))
            .unwrap();
        assert_eq!(s.files.len(), files);
        for f in &s.files {
            assert_eq!(page_contents(f).len(), sheets, "{}", f.display());
        }
    }
}

/// The interleaved (automatic duplex) export's pages, split into the fronts and
/// backs of each signature: `[(fronts, backs)]`.
fn interleaved_sides(layout: &[PageChoice], sheets: usize, rotate: bool, name: &str) -> Vec<(Vec<String>, Vec<String>)> {
    let flip = if rotate { DuplexFlip::LongEdge } else { DuplexFlip::ShortEdge };
    let o = ExportOptions {
        imposition: ImpositionOptions { sheets_per_signature: sheets, flip, ..Default::default() },
        creep_mm: 0.2,
        ..Default::default()
    };
    let path = out(name);
    export(Path::new(FIXTURE), Some(layout), &o, &path).unwrap();
    page_contents(&path)
        .chunks(2 * sheets)
        .map(|sig| {
            let fronts = sig.iter().step_by(2).cloned().collect();
            let backs = sig.iter().skip(1).step_by(2).cloned().collect();
            (fronts, backs)
        })
        .collect()
}

#[test]
fn fronts_and_backs_hold_exactly_the_interleaved_pages() {
    // 8 book pages, 2 sheets per signature: one signature whose inner sheet is
    // shifted by creep, so the two sheets' pages differ. 1 sheet per signature:
    // two signatures with different collation marks.
    let layout: Vec<_> = (0..4).map(|i| page(i, Some(0.5))).collect();
    for sheets in [1, 2] {
        for rotate in [false, true] {
            let want = interleaved_sides(&layout, sheets, rotate, &format!("interleaved-{sheets}-{rotate}.pdf"));
            for reverse in [false, true] {
                let dir = out_dir(&format!("manual-match-{sheets}-{rotate}-{reverse}"));
                let s = export(
                    Path::new(FIXTURE),
                    Some(&layout),
                    &one_side_at_a_time(sheets, reverse, rotate),
                    &dir.join("b.pdf"),
                )
                .unwrap();
                let runs: Vec<Vec<String>> = s.files.iter().map(|f| page_contents(f)).collect();
                assert_eq!(runs.len(), 2 * want.len());
                for (g, (fronts, backs)) in want.iter().enumerate() {
                    let case = format!("{sheets} sheets, rotate {rotate}, reverse {reverse}, signature {g}");
                    assert_eq!(&runs[2 * g], fronts, "{case}");
                    let mut got_backs = runs[2 * g + 1].clone();
                    if reverse {
                        got_backs.reverse();
                    }
                    assert_eq!(&got_backs, backs, "{case}");
                }
                // Together, exactly the pages of the interleaved export.
                let mut all: Vec<&String> = runs.iter().flatten().collect();
                let mut expected: Vec<&String> = want.iter().flat_map(|(f, b)| f.iter().chain(b)).collect();
                all.sort();
                expected.sort();
                assert_eq!(all, expected);
            }
        }
    }
}

#[test]
fn reverse_puts_the_last_sheets_back_first() {
    let layout: Vec<_> = (0..4).map(|i| page(i, Some(0.5))).collect();
    let backs = |reverse: bool| {
        let dir = out_dir(&format!("manual-reverse-{reverse}"));
        let s = export(Path::new(FIXTURE), Some(&layout), &one_side_at_a_time(2, reverse, false), &dir.join("b.pdf"))
            .unwrap();
        page_contents(&s.files[1])
    };
    let (forward, reversed) = (backs(false), backs(true));
    assert_ne!(forward[0], forward[1], "creep makes the sheets differ");
    assert_eq!(reversed, vec![forward[1].clone(), forward[0].clone()]);
}

#[test]
fn rotate_turns_only_the_backs_upside_down() {
    for rotate in [false, true] {
        let dir = out_dir(&format!("manual-rotate-{rotate}"));
        let s = export(Path::new(FIXTURE), None, &one_side_at_a_time(1, false, rotate), &dir.join("b.pdf")).unwrap();
        for (i, f) in s.files.iter().enumerate() {
            let is_backs = i % 2 == 1;
            for c in page_contents(f) {
                assert_eq!(c.starts_with("q -1 0 0 -1 "), is_backs && rotate, "{}: {c}", f.display());
            }
        }
    }
}

#[test]
fn run_names_follow_the_base_name() {
    let base = Path::new("/books/tome-sig03.pdf");
    assert_eq!(print_run_path(base, PrintRun::Fronts), Path::new("/books/tome-sig03-1-fronts.pdf"));
    assert_eq!(print_run_path(base, PrintRun::Backs), Path::new("/books/tome-sig03-2-backs.pdf"));
}

#[test]
fn never_overwrites_the_book_with_a_run_file() {
    let dir = out_dir("manual-no-overwrite");
    let book = dir.join("book-sig01-2-backs.pdf");
    std::fs::copy(FIXTURE, &book).unwrap();
    let err = export(&book, None, &one_side_at_a_time(1, false, true), &dir.join("book.pdf")).unwrap_err();
    assert!(err.0.contains("the book itself"), "{err}");
}

#[test]
fn test_sheet_is_two_sheets_printed_as_fronts_then_backs() {
    for reverse in [false, true] {
        for rotate in [false, true] {
            let dir = out_dir(&format!("test-sheet-{reverse}-{rotate}"));
            let files = test_sheet(Paper::A4, ManualBacks { reverse, rotate }, &dir.join("test.pdf")).unwrap();
            assert_eq!(file_names(&files), ["test-1-fronts.pdf", "test-2-backs.pdf"]);

            let fronts = page_contents(&files[0]);
            assert_eq!(fronts.len(), 2);
            assert!(fronts[0].contains("(SIDE 1)") && fronts[0].contains("(sheet A)"), "{}", fronts[0]);
            assert!(fronts[1].contains("(sheet B)"));
            assert!(fronts.iter().all(|c| !c.starts_with("q -1 0 0 -1 ")), "fronts are never turned");
            let edge = if rotate { "going in first again" } else { "goes in last" };
            assert!(fronts[0].contains(edge), "{}", fronts[0]);

            let backs = page_contents(&files[1]);
            assert_eq!(backs.len(), 2);
            let order: Vec<bool> = backs.iter().map(|c| c.contains("(sheet A)")).collect();
            assert_eq!(order, if reverse { [false, true] } else { [true, false] });
            for c in &backs {
                assert!(c.contains("(SIDE 2)"), "{c}");
                assert_eq!(c.starts_with("q -1 0 0 -1 "), rotate, "{c}");
            }
            let doc = Document::load(&files[1]).unwrap();
            let id = doc.get_pages()[&1];
            let media = doc.get_dictionary(id).unwrap().get(b"MediaBox").unwrap().as_array().unwrap();
            assert_eq!(media[2].as_float().unwrap().round(), 842.0, "A4 landscape");
        }
    }
}
