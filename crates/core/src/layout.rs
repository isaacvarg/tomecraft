//! Turning PDF pages into book pages: spotting two-page spreads and deciding
//! which half of which PDF page becomes each page of the book.
//!
//! Splitting never rasterizes. A book page is "PDF page N, left half" and the
//! writer later shows that half by cropping, so text and vector art stay sharp.

/// Size of one PDF page, in PDF points (1/72 inch). Rotation already applied.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PdfPageSize {
    pub width: f32,
    pub height: f32,
}

impl PdfPageSize {
    pub fn aspect(&self) -> f32 {
        self.width / self.height
    }
}

/// Which part of a PDF page a book page comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Whole,
    LeftHalf,
    RightHalf,
}

/// One page of the finished book.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BookPage {
    /// 0-based index into the source PDF.
    pub pdf_page: usize,
    pub part: Part,
}

/// A page wider than this aspect ratio is treated as a two-page spread.
/// Single book pages are portrait (about 0.65–0.8); spreads are about 1.3–1.6.
pub const SPREAD_ASPECT: f32 = 1.15;

pub fn looks_like_spread(size: PdfPageSize) -> bool {
    size.aspect() > SPREAD_ASPECT
}

/// Map PDF pages to book pages. `split[i]` says whether PDF page `i` should be
/// cut into two book pages; use [`detect_splits`] for a sensible default.
pub fn book_pages(split: &[bool]) -> Vec<BookPage> {
    let mut pages = Vec::with_capacity(split.len() * 2);
    for (pdf_page, &cut) in split.iter().enumerate() {
        if cut {
            pages.push(BookPage { pdf_page, part: Part::LeftHalf });
            pages.push(BookPage { pdf_page, part: Part::RightHalf });
        } else {
            pages.push(BookPage { pdf_page, part: Part::Whole });
        }
    }
    pages
}

/// Default split decision for each PDF page: split the ones that look like spreads.
pub fn detect_splits(sizes: &[PdfPageSize]) -> Vec<bool> {
    sizes.iter().map(|s| looks_like_spread(*s)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PORTRAIT: PdfPageSize = PdfPageSize { width: 396.0, height: 612.0 }; // 5.5 x 8.5 in
    const SPREAD: PdfPageSize = PdfPageSize { width: 792.0, height: 612.0 }; // two of those

    #[test]
    fn detects_spreads_but_not_single_pages() {
        assert!(looks_like_spread(SPREAD));
        assert!(!looks_like_spread(PORTRAIT));
    }

    #[test]
    fn covers_stay_whole_and_spreads_become_two_pages() {
        // Typical RPG export: single front cover, spreads, single back cover.
        let sizes = [PORTRAIT, SPREAD, SPREAD, PORTRAIT];
        let pages = book_pages(&detect_splits(&sizes));
        assert_eq!(pages.len(), 6);
        assert_eq!(pages[0], BookPage { pdf_page: 0, part: Part::Whole });
        assert_eq!(pages[1], BookPage { pdf_page: 1, part: Part::LeftHalf });
        assert_eq!(pages[2], BookPage { pdf_page: 1, part: Part::RightHalf });
        assert_eq!(pages[5], BookPage { pdf_page: 3, part: Part::Whole });
    }

    #[test]
    fn a_spread_can_be_kept_whole() {
        let pages = book_pages(&[false, true, false]);
        assert_eq!(pages.len(), 4);
        assert_eq!(pages[2].part, Part::RightHalf);
        assert_eq!(pages[3], BookPage { pdf_page: 2, part: Part::Whole });
    }
}
