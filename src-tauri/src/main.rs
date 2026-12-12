// Hide the console window on Windows release builds; harmless elsewhere.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{
    Manager, State,
    http::{Response, StatusCode, header},
};
use tomecraft_core::{
    imposition::{self, ImpositionOptions, ManualBacks, Plan},
    layout,
};
use tomecraft_export::{ExportOptions, PageScale, Paper};
use tomecraft_render::Renderer;

struct AppState {
    renderer: Renderer,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PdfPage {
    width: f32,
    height: f32,
    /// Looks like a two-page spread, so it's split by default.
    spread: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Book {
    doc_id: u64,
    path: String,
    name: String,
    pages: Vec<PdfPage>,
}

/// Open a PDF and report its pages. Thumbnails are fetched separately through
/// the `thumb://` scheme.
#[tauri::command]
async fn open_book(path: String, state: State<'_, AppState>) -> Result<Book, String> {
    let renderer = state.renderer.clone();
    let path = PathBuf::from(path);
    let opened = tauri::async_runtime::spawn_blocking({
        let path = path.clone();
        move || renderer.open(&path)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;

    Ok(Book {
        doc_id: opened.doc_id,
        name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        path: path.to_string_lossy().into_owned(),
        pages: opened
            .page_sizes
            .iter()
            .map(|s| PdfPage { width: s.width, height: s.height, spread: layout::looks_like_spread(*s) })
            .collect(),
    })
}

/// A PDF passed on the command line (e.g. "Open with Tomecraft"), if any.
#[tauri::command]
fn startup_file() -> Option<String> {
    std::env::args().skip(1).find(|a| a.to_lowercase().ends_with(".pdf"))
}

/// Plan the signatures for a book of `pages` pages.
#[tauri::command]
fn plan_signatures(pages: usize, options: ImpositionOptions) -> Plan {
    imposition::plan(pages, options)
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
enum PaperChoice {
    Letter,
    Legal,
    Tabloid,
    A4,
    A3,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExportRequest {
    source: String,
    output: String,
    /// Every PDF page once, in book order, each kept whole or cut at a point.
    pages: Vec<layout::PageChoice>,
    imposition: ImpositionOptions,
    paper: PaperChoice,
    actual_size: bool,
    creep_mm: f32,
    fold_marks: bool,
    collation_marks: bool,
    /// One PDF per signature, named after `output` (e.g. book-sig01.pdf).
    #[serde(default)]
    per_signature: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportResult {
    /// The first (or only) file written.
    path: String,
    /// Every file written, in print order.
    files: Vec<String>,
    book_pages: usize,
    signatures: usize,
    sheets: usize,
    blanks: usize,
    output_pages: usize,
}

fn paper_of(p: PaperChoice) -> Paper {
    match p {
        PaperChoice::Letter => Paper::Letter,
        PaperChoice::Legal => Paper::Legal,
        PaperChoice::Tabloid => Paper::Tabloid,
        PaperChoice::A4 => Paper::A4,
        PaperChoice::A3 => Paper::A3,
    }
}

/// Write the imposed, print-ready PDF, one PDF per signature, or (printing one
/// side at a time) a fronts and a backs PDF per signature.
#[tauri::command]
async fn export_book(request: ExportRequest) -> Result<ExportResult, String> {
    let opts = ExportOptions {
        imposition: request.imposition,
        paper: paper_of(request.paper),
        scale: if request.actual_size { PageScale::Actual } else { PageScale::Fit },
        creep_mm: request.creep_mm,
        fold_marks: request.fold_marks,
        collation_marks: request.collation_marks,
        per_signature: request.per_signature,
    };
    let summary = tauri::async_runtime::spawn_blocking(move || {
        tomecraft_export::export(request.source.as_ref(), Some(&request.pages), &opts, request.output.as_ref())
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;

    let files: Vec<String> = summary.files.iter().map(|f| f.to_string_lossy().into_owned()).collect();
    Ok(ExportResult {
        path: files.first().cloned().unwrap_or_default(),
        files,
        book_pages: summary.book_pages,
        signatures: summary.signatures,
        sheets: summary.sheets,
        blanks: summary.blanks,
        output_pages: summary.output_pages,
    })
}

/// Write the two-sheet test print for printing one side at a time: a fronts
/// file and a backs file named after `output`. Returns both, in printing order.
#[tauri::command]
async fn write_test_sheet(output: String, paper: PaperChoice, backs: ManualBacks) -> Result<Vec<String>, String> {
    let files = tauri::async_runtime::spawn_blocking(move || {
        tomecraft_export::test_sheet(paper_of(paper), backs, output.as_ref())
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    Ok(files.iter().map(|f| f.to_string_lossy().into_owned()).collect())
}

/// `thumb://localhost/<doc_id>/<page>?h=<pixels>` → JPEG of that PDF page.
fn serve_thumbnail(renderer: &Renderer, uri: &tauri::http::Uri) -> Response<Vec<u8>> {
    let not_found = |msg: String| {
        Response::builder()
            .status(StatusCode::NOT_FOUND)
            .header(header::CONTENT_TYPE, "text/plain")
            .body(msg.into_bytes())
            .unwrap()
    };
    let mut parts = uri.path().trim_matches('/').split('/');
    let (Some(Ok(doc_id)), Some(Ok(page))) =
        (parts.next().map(str::parse::<u64>), parts.next().map(str::parse::<usize>))
    else {
        return not_found(format!("bad thumbnail address: {uri}"));
    };
    let height = uri
        .query()
        .and_then(|q| q.split('&').find_map(|kv| kv.strip_prefix("h=")))
        .and_then(|h| h.parse().ok())
        .unwrap_or(240);

    match renderer.thumbnail(doc_id, page, height) {
        Ok(jpeg) => Response::builder()
            .header(header::CONTENT_TYPE, "image/jpeg")
            // The doc id is in the address, so a given address never changes.
            .header(header::CACHE_CONTROL, "max-age=31536000, immutable")
            .body(jpeg)
            .unwrap(),
        Err(e) => not_found(e.to_string()),
    }
}

fn main() {
    let renderer = Renderer::start().expect("couldn't load pdfium");

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState { renderer })
        .register_asynchronous_uri_scheme_protocol("thumb", |ctx, request, responder| {
            let renderer = ctx.app_handle().state::<AppState>().renderer.clone();
            let uri = request.uri().clone();
            std::thread::spawn(move || responder.respond(serve_thumbnail(&renderer, &uri)));
        })
        .invoke_handler(tauri::generate_handler![open_book, startup_file, plan_signatures, export_book, write_test_sheet])
        .run(tauri::generate_context!())
        .expect("error while running Tomecraft");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Same shape as `ExportRequest` in src/lib/core.ts.
    #[test]
    fn export_request_matches_the_frontend() {
        let json = r#"{
            "source": "/books/tome.pdf",
            "output": "/books/tome-booklet.pdf",
            "pages": [
                { "pdfPage": 0, "split": null },
                { "pdfPage": 2, "split": 0.47 },
                { "pdfPage": 1, "split": 0.5 },
                { "pdfPage": 3, "split": null }
            ],
            "imposition": {
                "sheetsPerSignature": 4,
                "keepLastPageLast": true,
                "flip": "longEdge",
                "printing": "oneSideAtATime",
                "backs": { "reverse": true, "rotate": false }
            },
            "paper": "a4",
            "actualSize": false,
            "creepMm": 0.1,
            "foldMarks": true,
            "collationMarks": false,
            "perSignature": true
        }"#;
        let r: ExportRequest = serde_json::from_str(json).unwrap();
        assert!(matches!(r.paper, PaperChoice::A4));
        assert_eq!(r.imposition.flip, tomecraft_core::imposition::DuplexFlip::LongEdge);
        assert!(r.imposition.one_side_at_a_time());
        assert_eq!(r.imposition.backs, ManualBacks { reverse: true, rotate: false });
        assert_eq!(r.pages.len(), 4);
        assert_eq!(r.pages[1], layout::PageChoice { pdf_page: 2, split: Some(0.47) });
        assert!(!r.collation_marks);
        assert!(r.per_signature);
    }

    /// Requests from before printing one side at a time existed still work.
    #[test]
    fn imposition_without_printer_settings_prints_both_sides() {
        let o: ImpositionOptions =
            serde_json::from_str(r#"{ "sheetsPerSignature": 4, "keepLastPageLast": true, "flip": "shortEdge" }"#).unwrap();
        assert!(!o.one_side_at_a_time());
        assert_eq!(o.backs, ManualBacks::default());
    }
}
