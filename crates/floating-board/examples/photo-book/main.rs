//! Physics-driven photo book: photo cards drift through the window on
//! randomized bezier paths, collide via the impulse sim, expire after a
//! lifetime and respawn under min/max population rules. A folded sticky
//! controls card governs the book. Run with `cargo run --example photo-book`.
//!
//! The modules live under `src/` in directory-module style - one type
//! per file with `mod.rs` re-exports (`#[path]` keeps Cargo's
//! `examples/<name>/main.rs` convention).

#[path = "src/mod.rs"]
mod photo_book;

/// Entry point - delegates to the module tree under `src/`.
fn main() {
    photo_book::run();
}
