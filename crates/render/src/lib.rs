//! Reading PDFs and rendering page thumbnails, using pdfium.
//!
//! Pdfium is not thread-safe, so a single worker thread owns it and the open
//! document. [`Renderer`] is a cheap, cloneable handle that sends jobs to that
//! thread and waits for the answer.

use std::{
    fmt,
    io::Cursor,
    path::{Path, PathBuf},
    sync::mpsc::{self, Sender},
    thread,
};

use pdfium_render::prelude::*;
use tomecraft_core::layout::PdfPageSize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderError(pub String);

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RenderError {}

impl From<PdfiumError> for RenderError {
    fn from(e: PdfiumError) -> Self {
        RenderError(format!("pdfium: {e:?}"))
    }
}

type Result<T> = std::result::Result<T, RenderError>;

/// A PDF that has been opened by the renderer.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenedPdf {
    /// Changes every time a PDF is opened, so stale thumbnail requests can be told apart.
    pub doc_id: u64,
    /// Size of every page, in points, with any page rotation already applied.
    pub page_sizes: Vec<PdfPageSize>,
}

enum Job {
    Open { path: PathBuf, reply: Sender<Result<OpenedPdf>> },
    Thumbnail { doc_id: u64, page: usize, height: u32, reply: Sender<Result<Vec<u8>>> },
}

#[derive(Clone)]
pub struct Renderer {
    jobs: Sender<Job>,
}

impl Renderer {
    /// Load pdfium and start the worker thread.
    ///
    /// See [`library_dirs`] for where the library is looked for; the system
    /// library path is tried last.
    pub fn start() -> Result<Self> {
        let (jobs, inbox) = mpsc::channel::<Job>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<()>>();

        thread::Builder::new()
            .name("pdfium".into())
            .spawn(move || {
                let pdfium = match bind() {
                    Ok(p) => {
                        let _ = ready_tx.send(Ok(()));
                        p
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                let mut doc: Option<(u64, PdfDocument)> = None;
                let mut next_id = 0u64;

                for job in inbox {
                    match job {
                        Job::Open { path, reply } => {
                            doc = None; // close the previous file first
                            let result = pdfium
                                .load_pdf_from_file(&path, None)
                                .map_err(|e| RenderError(format!("couldn't open {}: {e:?}", path.display())))
                                .map(|d| {
                                    next_id += 1;
                                    let sizes = d
                                        .pages()
                                        .iter()
                                        .map(|p| PdfPageSize { width: p.width().value, height: p.height().value })
                                        .collect();
                                    doc = Some((next_id, d));
                                    OpenedPdf { doc_id: next_id, page_sizes: sizes }
                                });
                            let _ = reply.send(result);
                        }
                        Job::Thumbnail { doc_id, page, height, reply } => {
                            let result = match &doc {
                                Some((id, d)) if *id == doc_id => render_jpeg(d, page, height),
                                _ => Err(RenderError("that PDF is no longer open".into())),
                            };
                            let _ = reply.send(result);
                        }
                    }
                }
            })
            .map_err(|e| RenderError(format!("couldn't start pdfium thread: {e}")))?;

        ready_rx
            .recv()
            .map_err(|_| RenderError("pdfium thread stopped while starting".into()))??;
        Ok(Self { jobs })
    }

    /// Open a PDF, replacing any previously opened one.
    pub fn open(&self, path: impl AsRef<Path>) -> Result<OpenedPdf> {
        self.ask(|reply| Job::Open { path: path.as_ref().to_path_buf(), reply })
    }

    /// Render one page (0-based) as a JPEG of the given pixel height.
    pub fn thumbnail(&self, doc_id: u64, page: usize, height: u32) -> Result<Vec<u8>> {
        self.ask(|reply| Job::Thumbnail { doc_id, page, height, reply })
    }

    fn ask<T>(&self, job: impl FnOnce(Sender<Result<T>>) -> Job) -> Result<T> {
        let (tx, rx) = mpsc::channel();
        self.jobs
            .send(job(tx))
            .map_err(|_| RenderError("pdfium thread has stopped".into()))?;
        rx.recv().map_err(|_| RenderError("pdfium thread has stopped".into()))?
    }
}

fn bind() -> Result<Pdfium> {
    let dirs = library_dirs(
        std::env::var_os("PDFIUM_DYNAMIC_LIB_PATH").map(PathBuf::from),
        std::env::current_exe().ok().as_deref(),
    );
    let attempts = dirs
        .iter()
        .map(|d| Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(d)))
        .chain(std::iter::once_with(Pdfium::bind_to_system_library));
    let mut last_err = None;
    for attempt in attempts {
        match attempt {
            Ok(b) => return Ok(Pdfium::new(b)),
            // The library can only be bound once per process; a second renderer
            // (e.g. in tests) reuses the existing binding.
            Err(PdfiumError::PdfiumLibraryBindingsAlreadyInitialized) => return Ok(Pdfium::default()),
            Err(e) => last_err = Some(e),
        }
    }
    Err(RenderError(format!("couldn't load the pdfium library: {last_err:?}")))
}

/// Folder, relative to the executable's folder, where the AppImage and the
/// .deb install libpdfium (`/usr/bin/tomecraft-app` → `/usr/lib/tomecraft`).
const BUNDLED_LIB_DIR: &str = "../lib/tomecraft";

/// Folders to look for libpdfium in, in order: `$PDFIUM_DYNAMIC_LIB_PATH`,
/// the executable's folder, then the bundled library folder next to it.
fn library_dirs(env_dir: Option<PathBuf>, exe: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = env_dir.into_iter().collect();
    if let Some(exe_dir) = exe.and_then(Path::parent) {
        dirs.push(exe_dir.to_path_buf());
        dirs.push(exe_dir.join(BUNDLED_LIB_DIR));
    }
    dirs
}

fn render_jpeg(doc: &PdfDocument, page: usize, height: u32) -> Result<Vec<u8>> {
    let index = PdfPageIndex::try_from(page).map_err(|_| RenderError(format!("no page {page}")))?;
    let page = doc.pages().get(index)?;
    let config = PdfRenderConfig::new()
        .set_target_height(height.clamp(16, 4096) as Pixels)
        .render_form_data(true);
    let image = page.render_with_config(&config)?.as_image()?.to_rgb8();
    let mut out = Cursor::new(Vec::new());
    image
        .write_to(&mut out, image::ImageFormat::Jpeg)
        .map_err(|e| RenderError(format!("couldn't encode thumbnail: {e}")))?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_var_comes_first_then_exe_dir_then_bundled_dir() {
        let dirs = library_dirs(Some("/opt/pdfium".into()), Some(Path::new("/app/usr/bin/tomecraft-app")));
        assert_eq!(
            dirs,
            [
                PathBuf::from("/opt/pdfium"),
                PathBuf::from("/app/usr/bin"),
                PathBuf::from("/app/usr/bin/../lib/tomecraft"),
            ]
        );
    }

    #[test]
    fn works_without_env_var_or_exe() {
        assert_eq!(library_dirs(None, Some(Path::new("/usr/bin/tomecraft-app"))).len(), 2);
        assert!(library_dirs(None, None).is_empty());
    }
}
