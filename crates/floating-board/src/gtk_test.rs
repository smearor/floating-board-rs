//! Test harness: `gtk4::init` panics when a second thread initializes
//! GTK, so every widget test body runs on one dedicated worker thread
//! (panics propagate back to the test thread). Headless environments
//! skip without failing.

use gtk4::init;
use gtk4::is_initialized;
use std::panic::AssertUnwindSafe;
use std::panic::catch_unwind;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::mpsc::Sender;
use std::sync::mpsc::channel;
use std::thread::spawn;

/// Runs `body` on the shared GTK worker thread.
pub(crate) fn gtk_test(body: impl FnOnce() + Send + 'static) {
    type Job = Box<dyn FnOnce() + Send>;
    fn worker() -> &'static Sender<Job> {
        static WORKER: OnceLock<Sender<Job>> = OnceLock::new();
        WORKER.get_or_init(|| {
            let (job_tx, job_rx) = channel::<Job>();
            spawn(move || {
                while let Ok(job) = job_rx.recv() {
                    job();
                }
            });
            job_tx
        })
    }
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let (done_tx, done_rx) = channel();
    worker()
        .send(Box::new(move || {
            // GTK init belongs on the worker thread - a headless host
            // skips instead of failing.
            let result = catch_unwind(AssertUnwindSafe(|| {
                if is_initialized() || init().is_ok() {
                    body();
                }
            }));
            done_tx.send(result).expect("result");
        }))
        .expect("worker");
    done_rx.recv().expect("worker done").expect("test panicked");
}
