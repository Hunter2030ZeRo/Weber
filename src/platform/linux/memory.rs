//! Compact desktop allocator tuning and background return of free pages.

/// Called once at process startup, before starting Servo, any helper threads,
/// or a custom backend. Do not change allocator settings for child processes.
#[cfg(target_env = "gnu")]
#[expect(
    unsafe_code,
    reason = "glibc mallopt accepts integer options before threaded initialization"
)]
pub(crate) fn configure_heap() {
    if std::env::var("WEBER_COMPACT_HEAP").as_deref() != Ok("1")
        || std::env::var("WEBER_INTERACTIVE").as_deref() != Ok("1")
        || std::env::var_os("MALLOC_TRIM_THRESHOLD_").is_some()
        || std::env::var_os("MALLOC_MMAP_THRESHOLD_").is_some()
        || std::env::var("GLIBC_TUNABLES").is_ok_and(|s| s.contains("glibc.malloc."))
    {
        return;
    }
    // Avoid a separate arena per short-lived worker on high-core-count
    // desktops. Honor explicit allocator configuration.
    // SAFETY: before worker startup, positive number of glibc arenas.
    if std::env::var_os("MALLOC_ARENA_MAX").is_none()
        && std::env::var_os("MALLOC_ARENA_TEST").is_none()
        && unsafe { libc::mallopt(libc::M_ARENA_MAX, 4) } == 0
    {
        eprintln!("Weber: allocator rejected the desktop arena limit");
    }
    // Avoid raising the dynamic trim/mmap thresholds after transient large
    // allocations. Large buffers can then be unmapped as soon as they die.
    // SAFETY: single-threaded startup, valid glibc option and nonnegative size.
    if unsafe { libc::mallopt(libc::M_TRIM_THRESHOLD, 128 * 1024) } == 0 {
        eprintln!("Weber: allocator rejected compact heap settings");
    }
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod platform {
    use std::{
        sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
        thread::JoinHandle,
        time::{Duration, Instant},
    };
    pub struct Reclaimer {
        started: Instant,
        disabled: bool,
        sender: Option<SyncSender<()>>,
        worker: Option<JoinHandle<()>>,
    }
    impl Reclaimer {
        pub fn new(started: Instant) -> Self {
            Self {
                started,
                disabled: std::env::var("WEBER_RECLAIM").as_deref() == Ok("0"),
                sender: None,
                worker: None,
            }
        }
        pub fn schedule(&mut self) {
            if self.disabled {
                return;
            }
            if self.sender.is_none() {
                let (sender, receiver) = mpsc::sync_channel(1);
                let started = self.started;
                let path = std::env::var_os("WEBER_TELEMETRY").map(std::path::PathBuf::from);
                match std::thread::Builder::new()
                    .name("weber-reclaim".into())
                    .spawn(move || {
                        while receiver.recv().is_ok() {
                            if !debounce(&receiver) {
                                break;
                            }
                            let result = reclaim();
                            if let Some(path) = &path {
                                crate::telemetry::write_event(path, started, result);
                            }
                        }
                    }) {
                    Ok(worker) => {
                        self.sender = Some(sender);
                        self.worker = Some(worker);
                    }
                    Err(error) => {
                        self.disabled = true;
                        log::warn!("Memory reclaimer unavailable: {error}");
                    }
                }
            }
            if let Some(sender) = &self.sender {
                let _ = sender.try_send(());
            }
        }
    }
    impl Drop for Reclaimer {
        fn drop(&mut self) {
            self.sender.take();
            if let Some(worker) = self.worker.take() {
                let _ = worker.join();
            }
        }
    }
    // Coalesce close bursts. Reclaim after 750ms quiet, or at most 2s of continued
    // requests. No thread/timer exists until a window/worker release requests it.
    fn debounce(receiver: &Receiver<()>) -> bool {
        let limit = Instant::now() + Duration::from_secs(2);
        loop {
            let remaining = limit.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return true;
            }
            match receiver.recv_timeout(remaining.min(Duration::from_millis(750))) {
                Ok(()) => {}
                Err(RecvTimeoutError::Timeout) => return true,
                Err(RecvTimeoutError::Disconnected) => return false,
            }
        }
    }
    #[expect(
        unsafe_code,
        reason = "glibc malloc_trim is MT-safe, accepts no pointers, and reclaims only already-free allocator pages"
    )]
    fn reclaim() -> serde_json::Value {
        let started = Instant::now();
        let released = unsafe { libc::malloc_trim(0) } != 0;
        serde_json::json!({ "stage": "memory-reclaim", "released": released,
            "durationMs": started.elapsed().as_secs_f64() * 1000.0 })
    }
    #[cfg(test)]
    mod tests {
        #[test]
        fn shutdown_cancels_pending_debounce() {
            let (sender, receiver) = std::sync::mpsc::sync_channel(1);
            drop(sender);
            assert!(!super::debounce(&receiver));
        }
    }
}
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
mod platform {
    pub struct Reclaimer;
    impl Reclaimer {
        pub fn new(_: std::time::Instant) -> Self {
            Self
        }
        pub fn schedule(&mut self) {}
    }
}
pub use platform::Reclaimer;

pub(crate) const RECLAIM_POLICY: &str = if cfg!(target_env = "gnu") {
    "glibc-window-worker-release"
} else {
    "none"
};

#[expect(
    unsafe_code,
    reason = "Read the current thread CPU clock into an initialized timespec"
)]
pub(crate) fn thread_cpu_ms() -> f64 {
    let mut value = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    if unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut value) } != 0 {
        return f64::NAN;
    }
    value.tv_sec as f64 * 1000.0 + value.tv_nsec as f64 / 1_000_000.0
}
