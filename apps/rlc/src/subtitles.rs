use anyhow::{anyhow, Result};
use crossbeam_channel::{bounded, Receiver, Sender};
use rlc_subs::{AssRenderer, RenderUpdate, SubtitleSource};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::*},
        Arc,
    },
    thread::JoinHandle,
    time::Duration,
};
pub enum Request {
    External(PathBuf),
    Embedded(PathBuf, usize),
}
pub struct Overlay {
    pub texture: egui::TextureId,
    pub rect: egui::Rect,
}
pub struct Subtitles {
    requests: Sender<(u64, Request)>,
    results: Receiver<(u64, rlc_core::Result<SubtitleSource>)>,
    token: Arc<AtomicU64>,
    stopped: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    renderer: Option<AssRenderer>,
    texture: Option<egui::TextureHandle>,
    bitmap_rect: Option<(i32, i32, usize, usize)>,
}
impl Subtitles {
    pub fn new() -> Self {
        let (requests, incoming) = bounded::<(u64, Request)>(1);
        let (outgoing, results) = bounded(1);
        let token = Arc::new(AtomicU64::new(0));
        let stopped = Arc::new(AtomicBool::new(false));
        let version = token.clone();
        let stop = stopped.clone();
        let worker = std::thread::spawn(move || {
            while !stop.load(Acquire) {
                let Ok((id, request)) = incoming.recv_timeout(Duration::from_millis(50)) else {
                    continue;
                };
                if version.load(Acquire) != id {
                    continue;
                }
                let result = match request {
                    Request::External(path) => rlc_subs::load_external(&path),
                    Request::Embedded(path, index) => {
                        rlc_subs::load_embedded(&path, index, &version, id)
                    }
                };
                let mut result = (id, result);
                while !stop.load(Acquire) && version.load(Acquire) == id {
                    match outgoing.send_timeout(result, Duration::from_millis(10)) {
                        Ok(()) => break,
                        Err(crossbeam_channel::SendTimeoutError::Timeout(value)) => result = value,
                        Err(_) => return,
                    }
                }
            }
        });
        Self {
            requests,
            results,
            token,
            stopped,
            worker: Some(worker),
            renderer: None,
            texture: None,
            bitmap_rect: None,
        }
    }
    pub fn clear(&mut self) {
        self.token.fetch_add(1, AcqRel);
        self.renderer = None;
        self.texture = None;
        self.bitmap_rect = None;
    }
    pub fn request(&mut self, request: Request) -> Result<()> {
        self.clear();
        let id = self.token.load(Acquire);
        self.requests
            .try_send((id, request))
            .map_err(|_| anyhow!("subtitle loader busy; please retry"))
    }
    pub fn update(
        &mut self,
        ctx: &egui::Context,
        position: i64,
        viewport: (f32, f32, f32, f32),
        scale: f32,
    ) -> Result<Option<Overlay>> {
        while let Ok((id, result)) = self.results.try_recv() {
            if self.token.load(Acquire) != id {
                continue;
            }
            self.renderer = Some(AssRenderer::new(result?)?);
        }
        let Some(renderer) = &mut self.renderer else {
            return Ok(None);
        };
        match renderer.render(
            position,
            viewport.2.max(1.0) as u32,
            viewport.3.max(1.0) as u32,
        )? {
            RenderUpdate::Unchanged => {}
            RenderUpdate::Clear => {
                self.texture = None;
                self.bitmap_rect = None;
            }
            RenderUpdate::Bitmap(bitmap) => {
                let image = egui::ColorImage::from_rgba_premultiplied(
                    [bitmap.width, bitmap.height],
                    &bitmap.rgba,
                );
                if let Some(texture) = &mut self.texture {
                    texture.set(image, egui::TextureOptions::LINEAR);
                } else {
                    self.texture =
                        Some(ctx.load_texture("subtitles", image, egui::TextureOptions::LINEAR));
                }
                self.bitmap_rect = Some((bitmap.x, bitmap.y, bitmap.width, bitmap.height));
            }
        }
        Ok(match (&self.texture, self.bitmap_rect) {
            (Some(texture), Some((x, y, w, h))) => Some(Overlay {
                texture: texture.id(),
                rect: egui::Rect::from_min_size(
                    egui::pos2(
                        (viewport.0 + x as f32) / scale,
                        (viewport.1 + y as f32) / scale,
                    ),
                    egui::vec2(w as f32 / scale, h as f32 / scale),
                ),
            }),
            _ => None,
        })
    }
}
impl Drop for Subtitles {
    fn drop(&mut self) {
        self.clear();
        self.stopped.store(true, Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
