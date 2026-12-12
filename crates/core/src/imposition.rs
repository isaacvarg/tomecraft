//! Arranging book pages onto sheets for saddle-stitched or sewn signatures.
//!
//! A sheet holds four book pages: two on the front, two on the back, side by
//! side on landscape paper. Sheets are folded in half and nested; a group of
//! nested sheets is a signature. Page numbers here are 1-based book pages.

/// What goes in one half of one side of a sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize), serde(tag = "kind", content = "page", rename_all = "lowercase"))]
pub enum Slot {
    /// A 1-based book page number.
    Page(usize),
    /// Padding added so the last signature is full.
    Blank,
}

/// One side of a sheet, as seen when looking at it: `[left, right]`.
pub type Side = [Slot; 2];

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Sheet {
    pub front: Side,
    pub back: Side,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Signature {
    /// Outermost sheet first.
    pub sheets: Vec<Sheet>,
}

/// How the printer turns the paper over when printing double-sided.
///
/// Sheets are landscape with two pages side by side. With a short-edge flip
/// the backs come out the right way up. Printers that only flip on the long
/// edge print them upside down, so the backs are rotated 180° to compensate
/// (Booklet Creator calls this "flip backs upside down").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize), serde(rename_all = "camelCase"))]
pub enum DuplexFlip {
    #[default]
    ShortEdge,
    LongEdge,
}

impl DuplexFlip {
    pub fn rotate_backs(self) -> bool {
        matches!(self, DuplexFlip::LongEdge)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize), serde(rename_all = "camelCase", default))]
pub struct ImpositionOptions {
    /// Sheets folded together per signature (each sheet = 4 pages).
    pub sheets_per_signature: usize,
    /// Put blank padding before the last page, so the back cover stays last.
    pub keep_last_page_last: bool,
    pub flip: DuplexFlip,
}

impl Default for ImpositionOptions {
    fn default() -> Self {
        Self { sheets_per_signature: 4, keep_last_page_last: true, flip: DuplexFlip::ShortEdge }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize), serde(rename_all = "camelCase"))]
pub struct Plan {
    pub page_count: usize,
    pub blanks: usize,
    pub rotate_backs: bool,
    pub signatures: Vec<Signature>,
}

impl Plan {
    pub fn sheet_count(&self) -> usize {
        self.signatures.iter().map(|s| s.sheets.len()).sum()
    }
}

/// Work out every sheet of every signature for a book of `page_count` pages.
pub fn plan(page_count: usize, opts: ImpositionOptions) -> Plan {
    let sheets = opts.sheets_per_signature.max(1);
    let per_sig = sheets * 4;
    let sig_count = page_count.div_ceil(per_sig).max(1);
    let blanks = sig_count * per_sig - page_count;

    // Reading order of every slot in the book, padding included.
    let mut order: Vec<Slot> = (1..=page_count).map(Slot::Page).collect();
    if blanks > 0 {
        let at = if opts.keep_last_page_last && page_count > 1 { page_count - 1 } else { page_count };
        order.splice(at..at, std::iter::repeat_n(Slot::Blank, blanks));
    }

    let signatures = order
        .chunks(per_sig)
        .map(|c| Signature {
            sheets: (0..sheets)
                .map(|k| Sheet {
                    front: [c[per_sig - 1 - 2 * k], c[2 * k]],
                    back: [c[2 * k + 1], c[per_sig - 2 - 2 * k]],
                })
                .collect(),
        })
        .collect();

    Plan { page_count, blanks, rotate_backs: opts.flip.rotate_backs(), signatures }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Slot::{Blank, Page as P};

    fn opts(sheets: usize) -> ImpositionOptions {
        ImpositionOptions { sheets_per_signature: sheets, ..Default::default() }
    }

    #[test]
    fn single_sheet_booklet() {
        let p = plan(4, opts(1));
        assert_eq!(p.blanks, 0);
        assert_eq!(p.signatures.len(), 1);
        assert_eq!(p.signatures[0].sheets, vec![Sheet { front: [P(4), P(1)], back: [P(2), P(3)] }]);
    }

    #[test]
    fn outer_and_inner_sheets_of_a_four_sheet_signature() {
        let p = plan(16, opts(4));
        let s = &p.signatures[0].sheets;
        assert_eq!(s[0], Sheet { front: [P(16), P(1)], back: [P(2), P(15)] });
        assert_eq!(s[3], Sheet { front: [P(10), P(7)], back: [P(8), P(9)] });
    }

    #[test]
    fn second_signature_continues_numbering() {
        let p = plan(32, opts(4));
        assert_eq!(p.signatures.len(), 2);
        assert_eq!(p.signatures[1].sheets[0].front, [P(32), P(17)]);
    }

    #[test]
    fn last_signature_is_padded_and_back_cover_stays_last() {
        // 126 pages in 16-page signatures: 8 signatures, 2 blanks.
        let p = plan(126, opts(4));
        assert_eq!(p.signatures.len(), 8);
        assert_eq!(p.blanks, 2);
        assert_eq!(p.sheet_count(), 32);
        let last = &p.signatures[7].sheets[0];
        // Outermost sheet of the last signature carries the first page of the
        // signature and the back cover.
        assert_eq!(last.front, [P(126), P(113)]);
        assert_eq!(last.back, [P(114), Blank]);
    }

    #[test]
    fn padding_can_go_at_the_very_end() {
        let p = plan(6, ImpositionOptions { sheets_per_signature: 2, keep_last_page_last: false, ..Default::default() });
        assert_eq!(p.signatures[0].sheets[0].front, [Blank, P(1)]);
    }

    #[test]
    fn every_page_appears_exactly_once() {
        for pages in [1, 7, 50, 126, 300] {
            for sheets in 1..=8 {
                let p = plan(pages, opts(sheets));
                let mut seen: Vec<usize> = p
                    .signatures
                    .iter()
                    .flat_map(|s| &s.sheets)
                    .flat_map(|sh| sh.front.iter().chain(sh.back.iter()))
                    .filter_map(|slot| match slot {
                        P(n) => Some(*n),
                        Blank => None,
                    })
                    .collect();
                seen.sort();
                assert_eq!(seen, (1..=pages).collect::<Vec<_>>(), "{pages} pages, {sheets} sheets");
            }
        }
    }

    #[test]
    fn only_long_edge_flip_rotates_backs() {
        assert!(!plan(8, opts(2)).rotate_backs);
        let p = plan(8, ImpositionOptions { flip: DuplexFlip::LongEdge, ..opts(2) });
        assert!(p.rotate_backs);
    }
}
