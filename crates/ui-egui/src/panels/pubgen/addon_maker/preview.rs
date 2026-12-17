use super::state::{PreviewBuildResult, RenderedPageFrame};
use pubgen_core::workspace::Language;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

static PREVIEW_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Default)]
pub struct PreviewRunner {
    rx: Option<Receiver<Result<PreviewBuildResult, String>>>,
    temp_dir: Option<PathBuf>,
}

impl PreviewRunner {
    pub fn is_running(&self) -> bool {
        self.rx.is_some()
    }

    pub fn start(&mut self, ctx: egui::Context, addon_dir: PathBuf, language: Language, custom_sample: Option<PathBuf>) -> Result<(), String> {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (ctx, addon_dir, language, custom_sample);
            return Err("Add-on test compile requires the desktop application.".into());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(prev) = self.temp_dir.take() {
                let _ = fs::remove_dir_all(prev);
            }
            let seq = PREVIEW_SEQ.fetch_add(1, Ordering::Relaxed);
            let out_path = std::env::temp_dir().join(format!("pgs_addon_preview_{}_{seq}", std::process::id()));
            fs::create_dir_all(&out_path).map_err(|e| format!("create preview dir: {e}"))?;
            self.temp_dir = Some(out_path.clone());
            let (tx, rx) = mpsc::channel();
            self.rx = Some(rx);

            thread::spawn(move || {
                let res = run_compile_and_raster(&addon_dir, &out_path, language, custom_sample.as_deref());
                let _ = tx.send(res);
                ctx.request_repaint();
            });
            Ok(())
        }
    }

    pub fn poll(&mut self) -> Option<Result<PreviewBuildResult, String>> {
        let rx = self.rx.as_ref()?;
        match rx.try_recv() {
            Ok(result) => {
                self.rx = None;
                Some(result)
            }
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.rx = None;
                Some(Err("Preview compiler worker thread exited unexpectedly".into()))
            }
        }
    }
}

impl Drop for PreviewRunner {
    fn drop(&mut self) {
        if let Some(dir) = self.temp_dir.take() {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn run_compile_and_raster(addon_dir: &Path, out_dir: &Path, language: Language, custom_sample: Option<&Path>) -> Result<PreviewBuildResult, String> {
    let report = pubgen_compile::preview_addon_project_with_sample(addon_dir, out_dir, language, custom_sample)?;
    let pdf_path = report.outputs.pdf.as_deref().map(PathBuf::from);
    let mut pages = Vec::new();

    if let Some(ref pdf) = pdf_path
        && pdf.is_file()
        && let Ok(pdf_bytes) = fs::read(pdf)
    {
        let page_count = designcraft_render::pdf_page_count(&pdf_bytes).unwrap_or(0);
        for page_idx in 0..page_count.min(24) {
            if let Some(pm) = designcraft_render::render_pdf_page(&pdf_bytes, page_idx, 1080) {
                let mut rgba = Vec::with_capacity(pm.data().len() * 4);
                for px in pm.data() {
                    let a = px.a;
                    if a == 0 {
                        rgba.extend_from_slice(&[255, 255, 255, 255]);
                    } else if a == 255 {
                        rgba.extend_from_slice(&[px.r, px.g, px.b, 255]);
                    } else {
                        let a_u32 = u32::from(a);
                        let r = ((u32::from(px.r) * 255 + a_u32 / 2) / a_u32).min(255) as u8;
                        let g = ((u32::from(px.g) * 255 + a_u32 / 2) / a_u32).min(255) as u8;
                        let b = ((u32::from(px.b) * 255 + a_u32 / 2) / a_u32).min(255) as u8;
                        rgba.extend_from_slice(&[r, g, b, 255]);
                    }
                }
                pages.push(RenderedPageFrame { page_num: page_idx + 1, width: usize::from(pm.width()), height: usize::from(pm.height()), rgba });
            }
        }
    }

    Ok(PreviewBuildResult { report, pdf_path, pages, language })
}
