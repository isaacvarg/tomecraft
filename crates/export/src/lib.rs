//! Writing the print-ready PDF.
//!
//! Every source page becomes a Form XObject (a reusable, vector copy of the
//! page). Each half of each printed sheet draws one of those through a clipping
//! rectangle, so splitting a spread is just showing half of it: text and
//! vector art stay exactly as sharp as in the original.
//!
//! The output is built inside the loaded source document, so the pages' fonts,
//! images and other resources are reused as they are. The old page tree is then
//! replaced and anything no longer used is pruned.

use std::{collections::HashMap, fmt, path::Path};

use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};
use tomecraft_core::{
    imposition::{self, ImpositionOptions, Side, Slot},
    layout::{self, BookPage, Part, PdfPageSize},
};

mod geometry;
use geometry::{Matrix, Rect};

const MM: f32 = 72.0 / 25.4;
/// Refuse page content that decompresses to more than this (guards against zip bombs).
const MAX_PAGE_CONTENT: usize = 512 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportError(pub String);

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ExportError {}

impl From<lopdf::Error> for ExportError {
    fn from(e: lopdf::Error) -> Self {
        ExportError(format!("pdf: {e}"))
    }
}

type Result<T> = std::result::Result<T, ExportError>;

/// The sheet of paper the printer takes. Sheets are used in landscape, with
/// two book pages side by side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Paper {
    Letter,
    Legal,
    Tabloid,
    A4,
    A3,
    /// Landscape width and height in millimetres.
    CustomMm { width: f32, height: f32 },
}

impl Paper {
    /// Landscape size in points.
    pub fn size(self) -> (f32, f32) {
        match self {
            Paper::Letter => (792.0, 612.0),
            Paper::Legal => (1008.0, 612.0),
            Paper::Tabloid => (1224.0, 792.0),
            Paper::A4 => (297.0 * MM, 210.0 * MM),
            Paper::A3 => (420.0 * MM, 297.0 * MM),
            Paper::CustomMm { width, height } => (width.max(height) * MM, width.min(height) * MM),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PageScale {
    /// Shrink or grow each book page to fill its half of the sheet.
    #[default]
    Fit,
    /// Print at the original size, centred (and cropped if it doesn't fit).
    Actual,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExportOptions {
    pub imposition: ImpositionOptions,
    pub paper: Paper,
    pub scale: PageScale,
    /// How far each sheet's pages move toward the fold, per sheet in from the
    /// outside, to make up for the paper's thickness. About the paper's
    /// thickness (0.1 mm for ordinary office paper) is a good start.
    pub creep_mm: f32,
    /// Short lines at the top and bottom of the fold on every sheet.
    pub fold_marks: bool,
    /// A small block on each signature's spine, stepped down one place per
    /// signature, so a stack of signatures shows a diagonal when in order.
    pub collation_marks: bool,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            imposition: ImpositionOptions::default(),
            paper: Paper::Letter,
            scale: PageScale::Fit,
            creep_mm: 0.0,
            fold_marks: true,
            collation_marks: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportSummary {
    pub book_pages: usize,
    pub signatures: usize,
    /// Physical sheets of paper.
    pub sheets: usize,
    pub blanks: usize,
    /// Pages in the written PDF (two per sheet: front and back).
    pub output_pages: usize,
}

/// A source page and how it's displayed (crop box and /Rotate applied).
#[derive(Debug, Clone, Copy)]
struct SourcePage {
    id: ObjectId,
    crop: Rect,
    rotate: i64,
}

impl SourcePage {
    fn displayed_size(&self) -> (f32, f32) {
        if self.rotate % 180 == 0 { (self.crop.w, self.crop.h) } else { (self.crop.h, self.crop.w) }
    }

    /// Maps the page's own coordinates to displayed ones, with the displayed
    /// page's bottom-left corner at the origin.
    fn displayed_transform(&self) -> Matrix {
        let Rect { x, y, w, h } = self.crop;
        match self.rotate {
            90 => Matrix([0.0, -1.0, 1.0, 0.0, -y, x + w]),
            180 => Matrix([-1.0, 0.0, 0.0, -1.0, x + w, y + h]),
            270 => Matrix([0.0, 1.0, -1.0, 0.0, y + h, -x]),
            _ => Matrix::translate(-x, -y),
        }
    }
}

/// Read the source page sizes, as the app and the export see them.
pub fn page_sizes(source: &Path) -> Result<Vec<PdfPageSize>> {
    let doc = load(source)?;
    Ok(source_pages(&doc)?
        .iter()
        .map(|p| {
            let (width, height) = p.displayed_size();
            PdfPageSize { width, height }
        })
        .collect())
}

/// Write the imposed PDF for `source` to `out`.
///
/// `splits[i]` says whether source page `i` is cut into two book pages; `None`
/// splits every page that looks like a two-page spread.
pub fn export(source: &Path, splits: Option<&[bool]>, opts: &ExportOptions, out: &Path) -> Result<ExportSummary> {
    let mut doc = load(source)?;
    let sources = source_pages(&doc)?;
    if sources.is_empty() {
        return Err(ExportError("the PDF has no pages".into()));
    }

    let splits: Vec<bool> = match splits {
        Some(s) if s.len() == sources.len() => s.to_vec(),
        Some(s) => {
            return Err(ExportError(format!(
                "got split choices for {} pages but the PDF has {}",
                s.len(),
                sources.len()
            )));
        }
        None => layout::detect_splits(
            &sources
                .iter()
                .map(|p| {
                    let (width, height) = p.displayed_size();
                    PdfPageSize { width, height }
                })
                .collect::<Vec<_>>(),
        ),
    };
    let book = layout::book_pages(&splits);
    let plan = imposition::plan(book.len(), opts.imposition);

    let (sheet_w, sheet_h) = opts.paper.size();
    let creep = opts.creep_mm.max(0.0) * MM;
    let pages_id = doc.new_object_id();
    let mut forms: HashMap<usize, ObjectId> = HashMap::new();
    let mut kids = Vec::new();

    for (g, sig) in plan.signatures.iter().enumerate() {
        for (k, sheet) in sig.sheets.iter().enumerate() {
            let shift = creep * k as f32;
            let collation = (opts.collation_marks && k == 0).then_some(g);
            for (side, is_back) in [(&sheet.front, false), (&sheet.back, true)] {
                let mut used: Vec<usize> = Vec::new();
                let mut ops = String::new();
                if is_back && plan.rotate_backs {
                    ops += &format!("q {} cm\n", Matrix([-1.0, 0.0, 0.0, -1.0, sheet_w, sheet_h]));
                }
                draw_side(
                    &mut doc,
                    &mut forms,
                    &mut used,
                    &mut ops,
                    &sources,
                    &book,
                    side,
                    (sheet_w, sheet_h),
                    opts.scale,
                    shift,
                )?;
                if is_back && plan.rotate_backs {
                    ops += "Q\n";
                }
                if !is_back {
                    if opts.fold_marks {
                        ops += &fold_marks(sheet_w, sheet_h);
                    }
                    if let Some(g) = collation {
                        ops += &collation_mark(g, sheet_w, sheet_h);
                    }
                }

                let mut xobjects = Dictionary::new();
                for i in used {
                    xobjects.set(format!("P{i}"), Object::Reference(forms[&i]));
                }
                let content = doc.add_object(Stream::new(Dictionary::new(), ops.into_bytes()));
                let page = doc.add_object(dictionary! {
                    "Type" => "Page",
                    "Parent" => pages_id,
                    "MediaBox" => vec![0.into(), 0.into(), sheet_w.into(), sheet_h.into()],
                    "Contents" => content,
                    "Resources" => dictionary! { "XObject" => xobjects },
                });
                kids.push(Object::Reference(page));
            }
        }
    }

    let output_pages = kids.len();
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => kids,
            "Count" => output_pages as i64,
        }),
    );

    // Point the document at the new pages. Drop catalog entries that refer to
    // the old pages (bookmarks, links, forms, tags) so pruning can remove them.
    let catalog = doc.catalog_mut()?;
    catalog.set("Pages", pages_id);
    for key in ["Outlines", "Dests", "OpenAction", "PageLabels", "StructTreeRoot", "MarkInfo", "AcroForm", "Names", "PageMode"] {
        catalog.remove(key.as_bytes());
    }
    doc.prune_objects();
    doc.compress();
    doc.save(out).map_err(|e| ExportError(format!("couldn't write {}: {e}", out.display())))?;

    Ok(ExportSummary {
        book_pages: book.len(),
        signatures: plan.signatures.len(),
        sheets: plan.sheet_count(),
        blanks: plan.blanks,
        output_pages,
    })
}

#[allow(clippy::too_many_arguments)]
fn draw_side(
    doc: &mut Document,
    forms: &mut HashMap<usize, ObjectId>,
    used: &mut Vec<usize>,
    ops: &mut String,
    sources: &[SourcePage],
    book: &[BookPage],
    side: &Side,
    (sheet_w, sheet_h): (f32, f32),
    scale: PageScale,
    creep_shift: f32,
) -> Result<()> {
    let half = sheet_w / 2.0;
    // Left half's fold is on its right edge, and the other way round.
    let slots = [(Rect { x: 0.0, y: 0.0, w: half, h: sheet_h }, creep_shift), (Rect { x: half, y: 0.0, w: half, h: sheet_h }, -creep_shift)];

    for (slot_content, (slot, shift)) in side.iter().zip(slots) {
        let Slot::Page(n) = *slot_content else { continue };
        let bp = book[n - 1];
        let src = &sources[bp.pdf_page];
        if let std::collections::hash_map::Entry::Vacant(e) = forms.entry(bp.pdf_page) {
            e.insert(make_form(doc, src)?);
        }
        if !used.contains(&bp.pdf_page) {
            used.push(bp.pdf_page);
        }

        let (dw, dh) = src.displayed_size();
        let (rx, rw) = match bp.part {
            Part::Whole => (0.0, dw),
            Part::LeftHalf => (0.0, dw / 2.0),
            Part::RightHalf => (dw / 2.0, dw / 2.0),
        };
        let s = match scale {
            PageScale::Fit => (slot.w / rw).min(slot.h / dh),
            PageScale::Actual => 1.0,
        };
        let placed = Rect {
            x: slot.x + (slot.w - rw * s) / 2.0 + shift,
            y: slot.y + (slot.h - dh * s) / 2.0,
            w: rw * s,
            h: dh * s,
        };
        let clip = placed.intersect(&slot);
        let m = src
            .displayed_transform()
            .then(Matrix::translate(-rx, 0.0))
            .then(Matrix::scale(s))
            .then(Matrix::translate(placed.x, placed.y));
        *ops += &format!(
            "q {} {} {} {} re W n {} cm /P{} Do Q\n",
            num(clip.x),
            num(clip.y),
            num(clip.w),
            num(clip.h),
            m,
            bp.pdf_page
        );
    }
    Ok(())
}

/// Turn a source page into a Form XObject that draws it in its own coordinates.
fn make_form(doc: &mut Document, src: &SourcePage) -> Result<ObjectId> {
    let content = doc.get_page_content_with_limit(src.id, MAX_PAGE_CONTENT)?;
    let mut dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Form",
        "BBox" => vec![src.crop.x.into(), src.crop.y.into(), (src.crop.x + src.crop.w).into(), (src.crop.y + src.crop.h).into()],
    };
    if let Some(res) = inherited(doc, src.id, b"Resources") {
        dict.set("Resources", res);
    }
    // Keep the page's transparency group so blending looks the same.
    if let Ok(group) = doc.get_dictionary(src.id).and_then(|p| p.get(b"Group")).cloned() {
        dict.set("Group", group);
    }
    Ok(doc.add_object(Stream::new(dict, content)))
}

fn fold_marks(w: f32, h: f32) -> String {
    let x = num(w / 2.0);
    format!("q 0.5 w 0.45 G {x} 0 m {x} 14 l S {x} {} m {x} {} l S Q\n", num(h - 14.0), num(h))
}

fn collation_mark(signature: usize, w: f32, h: f32) -> String {
    const MARK_H: f32 = 14.0;
    const MARGIN: f32 = 36.0;
    let steps = (((h - 2.0 * MARGIN) / MARK_H).floor() as usize).max(1);
    let y = h - MARGIN - ((signature % steps) + 1) as f32 * MARK_H;
    format!("q 0 g {} {} 6 {} re f Q\n", num(w / 2.0 - 3.0), num(y), num(MARK_H))
}

fn load(path: &Path) -> Result<Document> {
    let mut doc = Document::load(path).map_err(|e| ExportError(format!("couldn't read {}: {e}", path.display())))?;
    if doc.is_encrypted() {
        // Many PDFs are encrypted with an empty password just to set permissions.
        doc.decrypt("").map_err(|_| ExportError("the PDF is password protected".into()))?;
    }
    Ok(doc)
}

fn source_pages(doc: &Document) -> Result<Vec<SourcePage>> {
    doc.get_pages()
        .values()
        .map(|&id| {
            let media = inherited(doc, id, b"MediaBox")
                .and_then(|o| rect(doc, &o))
                .ok_or_else(|| ExportError(format!("page {id:?} has no MediaBox")))?;
            let crop = inherited(doc, id, b"CropBox")
                .and_then(|o| rect(doc, &o))
                .map(|c| c.intersect(&media))
                .filter(|c| c.w > 1.0 && c.h > 1.0)
                .unwrap_or(media);
            let rotate = inherited(doc, id, b"Rotate")
                .and_then(|o| doc.dereference(&o).ok().and_then(|(_, o)| o.as_i64().ok()))
                .unwrap_or(0)
                .rem_euclid(360);
            Ok(SourcePage { id, crop, rotate: rotate - rotate % 90 })
        })
        .collect()
}

/// A page attribute, looked up through the page tree as PDF inheritance requires.
fn inherited(doc: &Document, page: ObjectId, key: &[u8]) -> Option<Object> {
    let mut node = doc.get_dictionary(page).ok()?;
    for _ in 0..64 {
        if let Ok(v) = node.get(key) {
            return Some(v.clone());
        }
        node = doc.get_dictionary(node.get(b"Parent").ok()?.as_reference().ok()?).ok()?;
    }
    None
}

fn rect(doc: &Document, obj: &Object) -> Option<Rect> {
    let (_, obj) = doc.dereference(obj).ok()?;
    let nums: Vec<f32> = obj
        .as_array()
        .ok()?
        .iter()
        .filter_map(|o| doc.dereference(o).ok().and_then(|(_, o)| o.as_float().ok()))
        .collect();
    let [x0, y0, x1, y1] = nums[..] else { return None };
    Some(Rect { x: x0.min(x1), y: y0.min(y1), w: (x1 - x0).abs(), h: (y1 - y0).abs() })
}

fn num(v: f32) -> String {
    geometry::num(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src(rotate: i64) -> SourcePage {
        SourcePage { id: (1, 0), crop: Rect { x: 10.0, y: 20.0, w: 400.0, h: 600.0 }, rotate }
    }

    #[test]
    fn rotation_maps_the_crop_box_onto_the_displayed_page() {
        for rot in [0, 90, 180, 270] {
            let p = src(rot);
            let (w, h) = p.displayed_size();
            let m = p.displayed_transform();
            let corners = [(10.0, 20.0), (410.0, 20.0), (10.0, 620.0), (410.0, 620.0)];
            let mut seen: Vec<(i32, i32)> =
                corners.iter().map(|&c| m.apply(c)).map(|(x, y)| (x.round() as i32, y.round() as i32)).collect();
            seen.sort();
            let mut want = vec![(0, 0), (w as i32, 0), (0, h as i32), (w as i32, h as i32)];
            want.sort();
            assert_eq!(seen, want, "rotate {rot}");
        }
    }

    #[test]
    fn rotate_90_puts_the_pages_bottom_left_at_the_top_left() {
        // /Rotate 90 turns the page clockwise: its bottom-left corner ends up top-left.
        let p = src(90);
        let (_, h) = p.displayed_size();
        let (x, y) = p.displayed_transform().apply((10.0, 20.0));
        assert_eq!((x.round(), y.round()), (0.0, h));
    }

    #[test]
    fn paper_sizes_are_landscape() {
        for p in [Paper::Letter, Paper::A4, Paper::Legal, Paper::Tabloid, Paper::A3, Paper::CustomMm { width: 210.0, height: 297.0 }] {
            let (w, h) = p.size();
            assert!(w > h, "{p:?}");
        }
        assert_eq!(Paper::A4.size().0.round(), 842.0);
    }
}
