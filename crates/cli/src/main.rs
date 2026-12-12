use std::{path::PathBuf, process::ExitCode};

use clap::{Parser, Subcommand, ValueEnum};
use tomecraft_core::{
    imposition::{self, DuplexFlip, ImpositionOptions, Slot},
    layout,
};
use tomecraft_export::{ExportOptions, PageScale, Paper};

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
        /// Where to write the imposed PDF.
        #[arg(short, long)]
        output: PathBuf,
        /// Sheets folded together per signature (4 pages per sheet).
        #[arg(long, default_value_t = 4)]
        sheets: usize,
        /// How your printer flips the paper for double-sided printing.
        #[arg(long, value_enum, default_value_t = Flip::Short)]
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
        /// Put padding at the very end instead of before the back cover.
        #[arg(long)]
        pad_at_end: bool,
        #[arg(long)]
        no_fold_marks: bool,
        #[arg(long)]
        no_collation_marks: bool,
    },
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

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Plan { pages, sheets, flip, pad_at_end } => {
            let plan = imposition::plan(
                pages,
                ImpositionOptions {
                    sheets_per_signature: sheets,
                    keep_last_page_last: !pad_at_end,
                    flip: flip_of(flip),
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
            sheets,
            flip,
            paper,
            actual_size,
            creep,
            keep_whole,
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
            let mut splits = layout::detect_splits(&sizes);
            for n in keep_whole {
                if let Some(s) = n.checked_sub(1).and_then(|i| splits.get_mut(i)) {
                    *s = false;
                }
            }
            let opts = ExportOptions {
                imposition: ImpositionOptions {
                    sheets_per_signature: sheets,
                    keep_last_page_last: !pad_at_end,
                    flip: flip_of(flip),
                },
                paper: match paper {
                    PaperArg::Letter => Paper::Letter,
                    PaperArg::Legal => Paper::Legal,
                    PaperArg::Tabloid => Paper::Tabloid,
                    PaperArg::A4 => Paper::A4,
                    PaperArg::A3 => Paper::A3,
                },
                scale: if actual_size { PageScale::Actual } else { PageScale::Fit },
                creep_mm: creep,
                fold_marks: !no_fold_marks,
                collation_marks: !no_collation_marks,
            };
            match tomecraft_export::export(&input, Some(&splits), &opts, &output) {
                Ok(s) => println!(
                    "wrote {}: {} book pages, {} signatures, {} sheets ({} pdf pages), {} blank",
                    output.display(),
                    s.book_pages,
                    s.signatures,
                    s.sheets,
                    s.output_pages,
                    s.blanks
                ),
                Err(e) => {
                    eprintln!("tomecraft: {e}");
                    return ExitCode::FAILURE;
                }
            }
        }
    }
    ExitCode::SUCCESS
}
