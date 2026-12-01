//! The prefetch pipeline: decodes upcoming pool images ahead of the
//! spawn tick, so a due spawn lands its card in ~1 ms instead of
//! waiting out the glycin decode latency. `ready` plus in-flight
//! decodes stay topped at [`DEPTH`]; the shape and card-size draws
//! still happen at spawn time.

use crate::photo_book::scene::Scene;
use gtk4::prelude::FileExt;
use std::collections::VecDeque;
use std::path::Path;
use std::path::PathBuf;
use std::time::Instant;
use tracing::debug;

/// Ready-queue depth: one spawning card plus a buffer behind it.
const DEPTH: usize = 2;

/// A decoded pool image waiting for its spawn slot. The texture's
/// short edge covers `card_size` max, so any card box the later
/// shape/size draws produce is covered.
pub struct Prefetched {
    /// The pool path the image came from - its in-use mark is held
    /// until the spawned card releases it on removal.
    pub path: PathBuf,
    /// The image's natural pixel size - the aspect source for
    /// `scaled_extent` at spawn time.
    pub natural: (f64, f64),
    /// The decoded texture.
    pub texture: gtk4::gdk::MemoryTexture,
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

/// Reads `path`'s header and decodes it so the short edge covers
/// `edge` - large enough for any card box up to `card_size` max,
/// whatever shape the spawn later draws. Fully off the UI thread:
/// the header probe rides the blocking pool (a synchronous glycin
/// read costs tens of milliseconds), the decode the async glycin
/// pipeline.
#[tracing::instrument(level = "debug", skip_all, fields(path = %path.display()))]
async fn decode_prefetched(path: &Path, edge: f64) -> Option<Prefetched> {
    let header_started = Instant::now();
    let header_path = path.to_path_buf();
    let natural = gtk4::gio::spawn_blocking(move || {
        tracing::debug_span!("header_probe").in_scope(|| {
            gdk_pixbuf::Pixbuf::file_info(&header_path)
                .map(|(_format, width, height)| (f64::from(width), f64::from(height)))
                .filter(|(width, height)| *width > 0.0 && *height > 0.0)
        })
    })
    .await
    .ok()??;
    debug!(header_ms = header_started.elapsed().as_secs_f64() * 1000.0, "prefetch header probe");
    // `Cover` semantics: the short edge must reach `edge` so any card
    // box up to `card_size` max is covered - scaling up beyond the
    // natural size only wastes memory, the picture upscales anyway.
    let factor = (edge / natural.0.min(natural.1)).min(1.0);
    let (target_width, target_height) = ((natural.0 * factor).ceil() as i32, (natural.1 * factor).ceil() as i32);
    let read_started = Instant::now();
    // Entered across the await: the span must outlive the suspension
    // to show the *wait* as wall-time on the trace timeline (events
    // of other main-context tasks during the suspension nest inside
    // it - acceptable profiling noise).
    let read_span = tracing::debug_span!("file_read").entered();
    let stream = gtk4::gio::File::for_path(path).read_future(gtk4::glib::Priority::LOW).await.ok()?;
    drop(read_span);
    let read_ms = read_started.elapsed().as_secs_f64() * 1000.0;
    let scale_started = Instant::now();
    let decode_span = tracing::debug_span!("glycin_decode").entered();
    let pixbuf = gdk_pixbuf::Pixbuf::from_stream_at_scale_future(&stream, target_width, target_height, false)
        .await
        .ok()?;
    drop(decode_span);
    let scale_ms = scale_started.elapsed().as_secs_f64() * 1000.0;
    let texture_started = Instant::now();
    // Pixbuf straight-alpha pixels into a `MemoryTexture` - the
    // pixbuf paintable constructors are deprecated since GTK 4.12.
    let format = if pixbuf.n_channels() == 4 {
        gtk4::gdk::MemoryFormat::R8g8b8a8
    } else {
        gtk4::gdk::MemoryFormat::R8g8b8
    };
    let texture = tracing::debug_span!("memory_texture")
        .in_scope(|| gtk4::gdk::MemoryTexture::new(pixbuf.width(), pixbuf.height(), format, &pixbuf.read_pixel_bytes(), pixbuf.rowstride() as usize));
    debug!(
        read_ms,
        scale_ms,
        texture_ms = texture_started.elapsed().as_secs_f64() * 1000.0,
        target = format!("{target_width}x{target_height}"),
        "prefetch decode phases"
    );
    Some(Prefetched {
        path: path.to_path_buf(),
        natural,
        texture,
    })
}
