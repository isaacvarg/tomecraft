//! Turning PDF pages into book pages: spotting two-page spreads, deciding
//! where each is cut, and putting the pages in order.
//!
//! Splitting never rasterizes. A book page is "PDF page N, left of the cut" and
//! the writer later shows that part by cropping, so text and vector art stay sharp.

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
///
/// A split spread is cut at a fraction of its width (0.5 is the middle): the
/// left page is everything before the cut, the right page everything after.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Part {
    Whole,
    Left(f32),
    Right(f32),
}

impl Part {
    /// Where this part starts and how wide it is, as fractions of the PDF page width.
    pub fn span(self) -> (f32, f32) {
        match self {
            Part::Whole => (0.0, 1.0),
            Part::Left(at) => (0.0, at),
            Part::Right(at) => (at, 1.0 - at),
        }
    }

    /// The width, as a fraction of the PDF page, to size this part by when
    /// fitting it to a sheet. Both halves of a spread use the wider half, so
    /// they print at the same scale and neither gets clipped.
    pub fn fit_width(self) -> f32 {
        match self {
            Part::Whole => 1.0,
            Part::Left(at) | Part::Right(at) => at.max(1.0 - at),
        }
    }
}

/// One page of the finished book.
#[derive(Debug, Clone, Copy, PartialEq)]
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

/// The middle of a spread, where it's cut by default.
pub const MIDDLE: f32 = 0.5;
/// How far from the middle a cut may move, as fractions of the page width.
/// Gutters are rarely more than a few percent off-centre; this leaves room
/// without allowing a cut that drops most of a page.
pub const MIN_SPLIT: f32 = 0.25;
pub const MAX_SPLIT: f32 = 0.75;

/// Keep a cut position in range; anything that isn't a number becomes the middle.
pub fn clamp_split(at: f32) -> f32 {
    if at.is_finite() { at.clamp(MIN_SPLIT, MAX_SPLIT) } else { MIDDLE }
}

/// How one PDF page goes into the book. A list of these, in book order, is
/// the whole page layout: the order of the list is the order of the pages.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub struct PageChoice {
    /// 0-based index into the source PDF.
    pub pdf_page: usize,
    /// Cut into two book pages at this fraction of the width, or keep whole.
    pub split: Option<f32>,
}

/// PDF pages in their own order, each split in the middle or not.
/// `split[i]` says whether PDF page `i` is cut; use [`detect_splits`] for a sensible default.
pub fn choices_from_splits(split: &[bool]) -> Vec<PageChoice> {
    split.iter().enumerate().map(|(pdf_page, &cut)| PageChoice { pdf_page, split: cut.then_some(MIDDLE) }).collect()
}

/// The layout a freshly opened PDF gets: its own order, spreads cut in the middle.
pub fn default_choices(sizes: &[PdfPageSize]) -> Vec<PageChoice> {
    choices_from_splits(&detect_splits(sizes))
}

/// Why a page layout doesn't fit the PDF it's meant for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutError {
    /// The layout lists a different number of pages than the PDF has.
    WrongCount { got: usize, pdf_pages: usize },
    /// A 0-based PDF page index past the end of the PDF.
    NoSuchPage(usize),
    /// A 0-based PDF page index listed more than once.
    Repeated(usize),
}

impl std::fmt::Display for LayoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LayoutError::WrongCount { got, pdf_pages } => {
                write!(f, "got a layout for {got} pages but the PDF has {pdf_pages}")
            }
            LayoutError::NoSuchPage(i) => write!(f, "the layout uses pdf page {} but the PDF is shorter", i + 1),
            LayoutError::Repeated(i) => {
                write!(f, "the layout uses pdf page {} more than once", i + 1)
            }
        }
    }
}

impl std::error::Error for LayoutError {}

/// Check that a layout uses every page of a `pdf_pages`-page PDF exactly once.
pub fn check_choices(choices: &[PageChoice], pdf_pages: usize) -> Result<(), LayoutError> {
    if choices.len() != pdf_pages {
        return Err(LayoutError::WrongCount { got: choices.len(), pdf_pages });
    }
    let mut seen = vec![false; pdf_pages];
    for c in choices {
        let slot = seen.get_mut(c.pdf_page).ok_or(LayoutError::NoSuchPage(c.pdf_page))?;
        if std::mem::replace(slot, true) {
            return Err(LayoutError::Repeated(c.pdf_page));
        }
    }
    Ok(())
}

/// Map a page layout to book pages, in order. Split positions are clamped
/// to [`MIN_SPLIT`]..=[`MAX_SPLIT`].
pub fn book_pages(choices: &[PageChoice]) -> Vec<BookPage> {
    let mut pages = Vec::with_capacity(choices.len() * 2);
    for c in choices {
        let pdf_page = c.pdf_page;
        match c.split {
            Some(at) => {
                let at = clamp_split(at);
                pages.push(BookPage { pdf_page, part: Part::Left(at) });
                pages.push(BookPage { pdf_page, part: Part::Right(at) });
            }
            None => pages.push(BookPage { pdf_page, part: Part::Whole }),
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

    fn whole(pdf_page: usize) -> BookPage {
        BookPage { pdf_page, part: Part::Whole }
    }

    #[test]
    fn covers_stay_whole_and_spreads_become_two_pages() {
        // Typical RPG export: single front cover, spreads, single back cover.
        let sizes = [PORTRAIT, SPREAD, SPREAD, PORTRAIT];
        let pages = book_pages(&default_choices(&sizes));
        assert_eq!(pages.len(), 6);
        assert_eq!(pages[0], whole(0));
        assert_eq!(pages[1], BookPage { pdf_page: 1, part: Part::Left(0.5) });
        assert_eq!(pages[2], BookPage { pdf_page: 1, part: Part::Right(0.5) });
        assert_eq!(pages[5], whole(3));
    }

    #[test]
    fn a_spread_can_be_kept_whole() {
        let pages = book_pages(&choices_from_splits(&[false, true, false]));
        assert_eq!(pages.len(), 4);
        assert_eq!(pages[2].part, Part::Right(0.5));
        assert_eq!(pages[3], whole(2));
    }

    #[test]
    fn pages_follow_the_chosen_order() {
        let choices = [
            PageChoice { pdf_page: 2, split: None },
            PageChoice { pdf_page: 0, split: Some(0.4) },
            PageChoice { pdf_page: 1, split: None },
        ];
        assert_eq!(check_choices(&choices, 3), Ok(()));
        let pages = book_pages(&choices);
        assert_eq!(
            pages,
            vec![
                whole(2),
                BookPage { pdf_page: 0, part: Part::Left(0.4) },
                BookPage { pdf_page: 0, part: Part::Right(0.4) },
                whole(1),
            ]
        );
    }

    #[test]
    fn split_positions_are_clamped() {
        let pages = book_pages(&[PageChoice { pdf_page: 0, split: Some(0.01) }]);
        assert_eq!(pages[0].part, Part::Left(MIN_SPLIT));
        assert_eq!(clamp_split(0.99), MAX_SPLIT);
        assert_eq!(clamp_split(f32::NAN), MIDDLE);
        assert_eq!(clamp_split(0.47), 0.47);
    }

    #[test]
    fn the_halves_of_an_off_centre_cut_cover_the_page() {
        let (l0, lw) = Part::Left(0.4).span();
        let (r0, rw) = Part::Right(0.4).span();
        assert_eq!((l0, lw), (0.0, 0.4));
        assert_eq!(r0, 0.4);
        assert!((rw - 0.6).abs() < 1e-6);
        assert_eq!(Part::Whole.span(), (0.0, 1.0));
    }

    #[test]
    fn both_halves_fit_by_the_wider_one() {
        assert!((Part::Left(0.4).fit_width() - 0.6).abs() < 1e-6);
        assert!((Part::Right(0.4).fit_width() - 0.6).abs() < 1e-6);
        assert_eq!(Part::Left(0.5).fit_width(), 0.5);
        assert_eq!(Part::Whole.fit_width(), 1.0);
    }

    #[test]
    fn layouts_must_use_every_pdf_page_once() {
        let c = |pdf_page| PageChoice { pdf_page, split: None };
        assert_eq!(check_choices(&[c(0), c(1)], 3), Err(LayoutError::WrongCount { got: 2, pdf_pages: 3 }));
        assert_eq!(check_choices(&[c(0), c(3), c(1)], 3), Err(LayoutError::NoSuchPage(3)));
        assert_eq!(check_choices(&[c(0), c(1), c(1)], 3), Err(LayoutError::Repeated(1)));
        assert_eq!(check_choices(&[c(1), c(2), c(0)], 3), Ok(()));
    }
}
