//! The prefetch pipeline: decodes upcoming pool images ahead of the
//! spawn tick, so a due spawn lands its card in ~1 ms instead of
//! waiting out the glycin decode latency. `ready` plus in-flight
//! decodes stay topped at [`DEPTH`]; the shape and card-size draws
//! still happen at spawn time.

use crate::photo_book::scene::Scene;
use std::collections::VecDeque;
use std::path::Path;
use std::path::PathBuf;
use std::time::Instant;
use tracing::debug;

/// Ready-queue depth: one spawning card plus a buffer behind it.
const DEPTH: usize = 2;

/// A decoded pool image waiting for its spawn slot. The pixels' short
/// edge covers `card_size` max, so any card box the later shape/size
/// draws produce is covered.
pub struct Prefetched {
    /// The pool path the image came from - its in-use mark is held
    /// until the spawned card releases it on removal.
    pub path: PathBuf,
    /// The image's natural pixel size - the aspect source for
    /// `scaled_extent` at spawn time.
    pub natural: (f64, f64),
    /// Decoded pixels, `RGBA8` straight alpha, `width * height * 4`
    /// bytes - kept as CPU pixels so the content bake runs inside
    /// `gio::spawn_blocking` without touching `gdk` objects.
    pub pixels: Vec<u8>,
    /// Decoded width after the cover-downscale (pixels).
    pub width: u32,
    /// Decoded height after the cover-downscale (pixels).
    pub height: u32,
}

/// The prefetch slot machine: `refill` keeps `ready` plus in-flight
/// decodes at [`DEPTH`] while the pool can still offer images.
#[derive(Default)]
pub struct Prefetch {
    /// Decoded entries waiting for a spawn slot.
    ready: VecDeque<Prefetched>,
    /// Decodes currently running.
    in_flight: usize,
    /// Bumped on `clear` - in-flight decodes landing on a stale
    /// generation drop instead of joining `ready` for a pool that
    /// was reloaded meanwhile.
    generation: u64,
}

impl Prefetch {
    /// The next decoded image, if the queue holds one.
    pub fn take_ready(&mut self) -> Option<Prefetched> {
        self.ready.pop_front()
    }

    /// Drops every queued image - called when the pool reloads so
    /// stale paths never spawn. In-flight decodes notice the bumped
    /// generation and drop on completion; their paths' in-use marks
    /// were cleared by the reload already.
    pub fn clear(&mut self) {
        self.ready.clear();
        self.generation += 1;
    }

    /// Tops the pipeline up to [`DEPTH`]: each slot is a `pool.take`
    /// plus an async header-probe/decode landing in `ready`.
    pub fn refill(&mut self, scene: &Scene) {
        while self.ready.len() + self.in_flight < DEPTH {
            let Some(path) = scene.pool.borrow_mut().take() else {
                break;
            };
            self.in_flight += 1;
            let generation = self.generation;
            let edge = scene.population.borrow().card_size.max().as_raw();
            let scene = scene.clone();
            gtk4::glib::MainContext::default().spawn_local(async move {
                let decoded = decode_prefetched(&path, edge).await;
                let mut prefetch = scene.prefetch.borrow_mut();
                prefetch.in_flight -= 1;
                if let Some(entry) = decoded
                    && prefetch.generation == generation
                {
                    prefetch.ready.push_back(entry);
                }
                // The drop cases: a stale generation discards the
                // entry (the pool reload already cleared the in-use
                // mark); a decode failure leaves the mark set - the
                // file quarantines itself instead of hot-looping
                // through retries.
            });
        }
    }
}

/// Reads `path` and decodes it so the short edge covers `edge` -
/// large enough for any card box up to `card_size` max, whatever
/// shape the spawn later draws. Fully off the UI thread on the
/// blocking pool: `image` decodes natively (no glycin round-trip,
/// no gdk-pixbuf chunked main-context decode) and the `rayon`
/// feature parallelizes the resample filter.
#[tracing::instrument(level = "debug", skip_all, fields(path = %path.display()))]
async fn decode_prefetched(path: &Path, edge: f64) -> Option<Prefetched> {
    let path_owned = path.to_path_buf();
    gtk4::gio::spawn_blocking(move || {
        let decode_started = Instant::now();
        let bytes = tracing::debug_span!("file_read").in_scope(|| std::fs::read(&path_owned)).ok()?;
        let image = tracing::debug_span!("image_decode").in_scope(|| image::load_from_memory(&bytes)).ok()?;
        let natural = (image.width() as f64, image.height() as f64);
        // `Cover` semantics: the short edge must reach `edge` so any
        // card box up to `card_size` max is covered - scaling up
        // beyond the natural size only wastes memory.
        let factor = (edge / natural.0.min(natural.1)).min(1.0);
        let (width, height) = ((natural.0 * factor).ceil() as u32, (natural.1 * factor).ceil() as u32);
        let scaled = if factor < 1.0 {
            tracing::debug_span!("cover_resize").in_scope(|| image.resize_exact(width, height, image::imageops::FilterType::Lanczos3))
        } else {
            image
        };
        let pixels = scaled.to_rgba8().into_raw();
        debug!(
            decode_ms = decode_started.elapsed().as_secs_f64() * 1000.0,
            target = format!("{}x{}", scaled.width(), scaled.height()),
            "prefetch decode"
        );
        Some(Prefetched {
            path: path_owned,
            natural,
            pixels,
            width: scaled.width(),
            height: scaled.height(),
        })
    })
    .await
    .ok()?
}
