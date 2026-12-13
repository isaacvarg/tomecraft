use std::{path::PathBuf, process::ExitCode};

use clap::{Args, Parser, Subcommand, ValueEnum};
use tomecraft_core::{
    imposition::{self, DuplexFlip, ImpositionOptions, ManualBacks, Printing, Slot},
    layout,
};
use tomecraft_export::{ExportOptions, PageScale, Paper};
use tomecraft_update::Program;

/// Tomecraft from the terminal: handy for checking the maths without the GUI.
#[derive(Parser)]
#[command(name = "tomecraft", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show which pages go on each sheet of each signature.
    Plan {
        /// Number of pages in the book (after splitting spreads).
        #[arg(long)]
        pages: usize,
        /// Sheets folded together per signature (4 pages per sheet).
        #[arg(long, default_value_t = 4)]
        sheets: usize,
        /// How your printer flips the paper for double-sided printing.
        #[arg(long, value_enum, default_value_t = Flip::Short)]
        flip: Flip,
        /// Put padding at the very end instead of before the back cover.
        #[arg(long)]
        pad_at_end: bool,
    },
    /// Write a print-ready PDF of folded signatures.
    Export {
        /// The book PDF.
        input: PathBuf,
        /// Where to write the imposed PDF. With --per-signature, the files are
        /// named after it: -o book.pdf writes book-sig01.pdf, book-sig02.pdf, …
        /// With --manual-duplex: book-sig01-1-fronts.pdf, book-sig01-2-backs.pdf, …
        #[arg(short, long)]
        output: PathBuf,
        /// For printers without automatic duplex: write each signature's fronts
        /// and backs to separate files, to print one side at a time.
        #[arg(long)]
        manual_duplex: bool,
        #[command(flatten)]
        backs: BackArgs,
        /// Write each signature to its own PDF instead of one file.
        #[arg(long)]
        per_signature: bool,
        /// Sheets folded together per signature (4 pages per sheet).
        #[arg(long, default_value_t = 4)]
        sheets: usize,
        /// How your printer flips the paper for double-sided printing.
        #[arg(long, value_enum, default_value_t = Flip::Short, conflicts_with = "manual_duplex")]
        flip: Flip,
        #[arg(long, value_enum, default_value_t = PaperArg::Letter)]
        paper: PaperArg,
        /// Print pages at their original size instead of fitting them to the sheet.
        #[arg(long)]
        actual_size: bool,
        /// Shift inner sheets' pages toward the fold by this many mm per sheet.
        #[arg(long, default_value_t = 0.0)]
        creep: f32,
        /// PDF page numbers (1-based) of spreads to keep whole, e.g. 3,7.
        #[arg(long, value_delimiter = ',')]
        keep_whole: Vec<usize>,
        /// Cut a PDF page somewhere other than the middle: PAGE:FRACTION of its
        /// width, e.g. 3:0.48. Repeat or comma-separate for several pages.
        #[arg(long, value_delimiter = ',', value_parser = parse_split_at, value_name = "PAGE:FRACTION")]
        split_at: Vec<(usize, f32)>,
        /// Book order as PDF page numbers (1-based), listing every page once,
        /// e.g. 1,3,2,4. Defaults to the PDF's own order.
        #[arg(long, value_delimiter = ',')]
        order: Vec<usize>,
        /// Put padding at the very end instead of before the back cover.
        #[arg(long)]
        pad_at_end: bool,
        #[arg(long)]
        no_fold_marks: bool,
        #[arg(long)]
        no_collation_marks: bool,
    },
    /// Write a two-sheet test print for printing one side at a time, as a
    /// fronts file and a backs file (test.pdf → test-1-fronts.pdf,
    /// test-2-backs.pdf). Print the fronts, turn the stack over, print the
    /// backs: each sheet should say the same letter on both sides, the right
    /// way up. If not, change --reverse-backs or --rotate-backs.
    TestSheet {
        /// Name for the test files.
        output: PathBuf,
        #[arg(long, value_enum, default_value_t = PaperArg::Letter)]
        paper: PaperArg,
        #[command(flatten)]
        backs: BackArgs,
    },
    /// Show this version of Tomecraft, how it was installed, and how to update it.
    Version,
    /// Check GitHub for a newer release, and show how to update to it.
    Update,
}

/// How the backs are prepared when printing one side at a time. The defaults
/// suit a printer that feeds from a rear tray and stacks its output face up.
#[derive(Args)]
struct BackArgs {
    /// Print the backs last sheet first (usual for printers that stack face down).
    #[arg(long, overrides_with = "no_reverse_backs")]
    reverse_backs: bool,
    /// Print the backs first sheet first (the default).
    #[arg(long)]
    no_reverse_backs: bool,
    /// Turn the backs upside down (the default): right when you put the stack
    /// back with the edge that came out first going in first again.
    #[arg(long)]
    rotate_backs: bool,
    /// Leave the backs the right way up: right when you turn the stack end over
    /// end, so the edge that came out first goes in last.
    #[arg(long, overrides_with = "rotate_backs")]
    no_rotate_backs: bool,
}

impl BackArgs {
    fn backs(&self) -> ManualBacks {
        // Each pair overrides itself, so at most one of the two is set.
        let default = ManualBacks::default();
        ManualBacks {
            reverse: self.reverse_backs || (!self.no_reverse_backs && default.reverse),
            rotate: self.rotate_backs || (!self.no_rotate_backs && default.rotate),
        }
    }
}

fn paper_of(p: PaperArg) -> Paper {
    match p {
        PaperArg::Letter => Paper::Letter,
        PaperArg::Legal => Paper::Legal,
        PaperArg::Tabloid => Paper::Tabloid,
        PaperArg::A4 => Paper::A4,
        PaperArg::A3 => Paper::A3,
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum PaperArg {
    Letter,
    Legal,
    Tabloid,
    A4,
    A3,
}

#[derive(Clone, Copy, ValueEnum)]
enum Flip {
    Short,
    Long,
}

fn slot(s: Slot) -> String {
    match s {
        Slot::Page(n) => n.to_string(),
        Slot::Blank => "·".into(),
    }
}

fn flip_of(f: Flip) -> DuplexFlip {
    match f {
        Flip::Short => DuplexFlip::ShortEdge,
        Flip::Long => DuplexFlip::LongEdge,
    }
}

/// How to print each pair of files, matching the back settings.
fn manual_steps(backs: ManualBacks) -> String {
    let turn = if backs.rotate {
        "turn it over and put it back in the tray with the edge that came out first going in first again"
    } else {
        "turn it over end to end and put it back in the tray, so the edge that came out first goes in last"
    };
    format!(
        "To print: print the 1-fronts file. Take the stack out without reordering it, {turn}. \
         Then print the 2-backs file{}.",
        match (backs.reverse, backs.rotate) {
            (false, false) => "",
            (true, false) => " (it starts with the last sheet, to match)",
            (false, true) => " (its pages are upside down, to match)",
            (true, true) => " (it starts with the last sheet and its pages are upside down, to match)",
        }
    )
}

fn parse_split_at(s: &str) -> Result<(usize, f32), String> {
    let (page, at) = s.split_once(':').ok_or("expected PAGE:FRACTION, e.g. 3:0.48")?;
    let page: usize = page.trim().parse().map_err(|_| format!("{page:?} isn't a page number"))?;
    let at: f32 = at.trim().parse().map_err(|_| format!("{at:?} isn't a number"))?;
    if page == 0 {
        return Err("page numbers start at 1".into());
    }
    if !(layout::MIN_SPLIT..=layout::MAX_SPLIT).contains(&at) {
        return Err(format!("the cut must be between {} and {} of the width", layout::MIN_SPLIT, layout::MAX_SPLIT));
    }
    Ok((page, at))
}

/// The page layout for `export`: detected spreads, adjusted by the options.
fn choose_pages(
    sizes: &[layout::PdfPageSize],
    keep_whole: &[usize],
    split_at: &[(usize, f32)],
    order: &[usize],
) -> Result<Vec<layout::PageChoice>, String> {
    let mut choices = layout::default_choices(sizes);
    let index =
        |n: usize| n.checked_sub(1).filter(|&i| i < sizes.len()).ok_or_else(|| format!("the PDF has no page {n}"));
    for &n in keep_whole {
        choices[index(n)?].split = None;
    }
    for &(n, at) in split_at {
        choices[index(n)?].split = Some(at);
    }
    if order.is_empty() {
        return Ok(choices);
    }
    let ordered = order.iter().map(|&n| index(n).map(|i| choices[i])).collect::<Result<Vec<_>, _>>()?;
    layout::check_choices(&ordered, choices.len()).map_err(|e| format!("--order: {e}"))?;
    Ok(ordered)
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Plan { pages, sheets, flip, pad_at_end } => {
            let plan = imposition::plan(
                pages,
                ImpositionOptions {
                    sheets_per_signature: sheets,
                    keep_last_page_last: !pad_at_end,
                    flip: flip_of(flip),
                    ..Default::default()
                },
            );
            println!(
                "{} pages → {} signatures, {} sheets, {} blank{}{}",
                plan.page_count,
                plan.signatures.len(),
                plan.sheet_count(),
                plan.blanks,
                if plan.blanks == 1 { "" } else { "s" },
                if plan.rotate_backs { ", backs rotated 180°" } else { "" },
            );
            for (i, sig) in plan.signatures.iter().enumerate() {
                println!("\nsignature {}", i + 1);
                for (k, sh) in sig.sheets.iter().enumerate() {
                    println!(
                        "  sheet {}  front {:>4} | {:<4}  back {:>4} | {:<4}",
                        k + 1,
                        slot(sh.front[0]),
                        slot(sh.front[1]),
                        slot(sh.back[0]),
                        slot(sh.back[1]),
                    );
                }
            }
        }
        Command::Export {
            input,
            output,
            manual_duplex,
            backs,
            per_signature,
            sheets,
            flip,
            paper,
            actual_size,
            creep,
            keep_whole,
            split_at,
            order,
            pad_at_end,
            no_fold_marks,
            no_collation_marks,
        } => {
            let sizes = match tomecraft_export::page_sizes(&input) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("tomecraft: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let pages = match choose_pages(&sizes, &keep_whole, &split_at, &order) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("tomecraft: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let opts = ExportOptions {
                imposition: ImpositionOptions {
                    sheets_per_signature: sheets,
                    keep_last_page_last: !pad_at_end,
                    flip: flip_of(flip),
                    printing: if manual_duplex { Printing::OneSideAtATime } else { Printing::BothSides },
                    backs: backs.backs(),
                },
                paper: paper_of(paper),
                scale: if actual_size { PageScale::Actual } else { PageScale::Fit },
                creep_mm: creep,
                fold_marks: !no_fold_marks,
                collation_marks: !no_collation_marks,
                per_signature,
            };
            match tomecraft_export::export(&input, Some(&pages), &opts, &output) {
                Ok(s) => {
                    let wrote = match &s.files[..] {
                        [one] => one.display().to_string(),
                        [first, .., last] => format!("{} files, {} … {}", s.files.len(), first.display(), last.display()),
                        [] => output.display().to_string(),
                    };
                    println!(
                        "wrote {wrote}: {} book pages, {} signatures, {} sheets ({} pdf pages), {} blank",
                        s.book_pages, s.signatures, s.sheets, s.output_pages, s.blanks
                    );
                    if manual_duplex {
                        println!("{}", manual_steps(opts.imposition.backs));
                    }
                }
                Err(e) => {
                    eprintln!("tomecraft: {e}");
                    return ExitCode::FAILURE;
                }
            }
        }
        Command::Version => version(),
        Command::Update => return update(),
        Command::TestSheet { output, paper, backs } => {
            let backs = backs.backs();
            match tomecraft_export::test_sheet(paper_of(paper), backs, &output) {
                Ok(files) => {
                    for f in &files {
                        println!("wrote {}", f.display());
                    }
                    println!("{}", manual_steps(backs));
                    println!(
                        "Then check: each sheet should say the same letter on both sides (if not, add {}),\n\
                         and side 2 should be the right way up when you turn the sheet like a page (if not, add {}).",
                        if backs.reverse { "--no-reverse-backs" } else { "--reverse-backs" },
                        if backs.rotate { "--no-rotate-backs" } else { "--rotate-backs" },
                    );
                }
                Err(e) => {
                    eprintln!("tomecraft: {e}");
                    return ExitCode::FAILURE;
                }
            }
        }
    }
    ExitCode::SUCCESS
}

fn this_install() -> tomecraft_update::Install {
    let exe = std::env::current_exe().unwrap_or_default();
    tomecraft_update::detect(&exe, &tomecraft_update::Places::from_env())
}

fn print_steps(steps: &tomecraft_update::Steps) {
    println!("{}", steps.summary);
    if let Some(url) = &steps.download {
        println!("  download {url}");
    }
    for c in &steps.commands {
        println!("  {c}");
    }
}

/// `tomecraft version`: works offline.
fn version() {
    let install = this_install();
    println!("tomecraft {}", tomecraft_update::VERSION);
    println!("installed as: {}", install.label());
    println!("\nTo update: run `tomecraft update` to check for a newer release.");
    print_steps(&tomecraft_update::steps(&install, Program::Cli, None));
}

/// `tomecraft update`: compares with the latest release and shows how to update.
fn update() -> ExitCode {
    let check = match tomecraft_update::check() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("tomecraft: couldn't check for updates: {e}");
            return ExitCode::FAILURE;
        }
    };
    if !check.newer {
        println!("tomecraft {} is the latest version.", check.current);
        return ExitCode::SUCCESS;
    }
    println!("tomecraft {} is out (you have {}).", check.latest.version, check.current);
    println!("What's new: {}\n", check.latest.url);
    print_steps(&tomecraft_update::steps(&this_install(), Program::Cli, Some(&check.latest)));
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use layout::{PageChoice, PdfPageSize};

    const PORTRAIT: PdfPageSize = PdfPageSize { width: 396.0, height: 612.0 };
    const SPREAD: PdfPageSize = PdfPageSize { width: 792.0, height: 612.0 };

    #[test]
    fn split_at_takes_a_page_and_a_fraction() {
        assert_eq!(parse_split_at("3:0.48"), Ok((3, 0.48)));
        assert!(parse_split_at("3").is_err());
        assert!(parse_split_at("0:0.5").is_err());
        assert!(parse_split_at("2:0.9").is_err());
    }

    #[test]
    fn options_adjust_the_detected_layout() {
        let sizes = [PORTRAIT, SPREAD, SPREAD, PORTRAIT];
        let pages = choose_pages(&sizes, &[3], &[(2, 0.45)], &[1, 3, 2, 4]).unwrap();
        assert_eq!(
            pages,
            vec![
                PageChoice { pdf_page: 0, split: None },
                PageChoice { pdf_page: 2, split: None },
                PageChoice { pdf_page: 1, split: Some(0.45) },
                PageChoice { pdf_page: 3, split: None },
            ]
        );
        assert!(choose_pages(&sizes, &[], &[], &[1, 2, 3]).unwrap_err().contains("3 pages"));
        assert!(choose_pages(&sizes, &[], &[], &[1, 2, 3, 9]).unwrap_err().contains("no page 9"));
    }

    #[test]
    fn back_flags_override_the_defaults() {
        let parse = |args: &[&str]| {
            let mut all = vec!["tomecraft", "test-sheet", "t.pdf"];
            all.extend_from_slice(args);
            match Cli::try_parse_from(all).unwrap().command {
                Command::TestSheet { backs, .. } => backs.backs(),
                _ => unreachable!(),
            }
        };
        assert_eq!(parse(&[]), ManualBacks::default());
        assert_eq!(parse(&["--reverse-backs", "--no-rotate-backs"]), ManualBacks { reverse: true, rotate: false });
        assert!(!parse(&["--reverse-backs", "--no-reverse-backs"]).reverse);
        assert!(parse(&["--no-rotate-backs", "--rotate-backs"]).rotate);
    }

    #[test]
    fn flip_does_not_go_with_manual_duplex() {
        let args = ["tomecraft", "export", "b.pdf", "-o", "o.pdf", "--manual-duplex"];
        assert!(Cli::try_parse_from(args).is_ok());
        assert!(Cli::try_parse_from(args.iter().chain(&["--flip", "long"])).is_err());
    }
}
