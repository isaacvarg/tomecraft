use clap::{Parser, Subcommand, ValueEnum};
use tomecraft_core::imposition::{self, DuplexFlip, ImpositionOptions, Slot};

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

fn main() {
    match Cli::parse().command {
        Command::Plan { pages, sheets, flip, pad_at_end } => {
            let plan = imposition::plan(
                pages,
                ImpositionOptions {
                    sheets_per_signature: sheets,
                    keep_last_page_last: !pad_at_end,
                    flip: match flip {
                        Flip::Short => DuplexFlip::ShortEdge,
                        Flip::Long => DuplexFlip::LongEdge,
                    },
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
    }
}
