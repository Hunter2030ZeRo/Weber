/// Give applications with frequent DOM replacements less room for dead nodes
/// between collections. These are scheduling hints, not a heap size limit.
pub(crate) fn heap_preferences(compact: bool) -> servo::Preferences {
    preferences(
        compact,
        std::env::var("WEBER_INTERACTIVE").as_deref() == Ok("1"),
    )
}

fn preferences(compact: bool, interactive: bool) -> servo::Preferences {
    let defaults = servo::Preferences::default();
    if !compact {
        return defaults;
    }
    servo::Preferences {
        // Leave headroom for the first burst without letting repeated
        // collections ratchet up the threshold during continuous input.
        js_mem_gc_malloc_threshold_base_mb: if interactive { 20 } else { 16 },
        js_mem_gc_low_frequency_heap_growth: 120,
        js_mem_gc_high_frequency_heap_growth_min: 120,
        js_mem_gc_high_frequency_heap_growth_max: if interactive { 120 } else { 150 },
        ..defaults
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn interactive_heap_requires_the_compact_opt_in() {
        let off = super::preferences(false, true);
        let plain = super::preferences(true, false);
        let interactive = super::preferences(true, true);
        assert_eq!(
            off.js_mem_gc_malloc_threshold_base_mb,
            servo::Preferences::default().js_mem_gc_malloc_threshold_base_mb
        );
        assert_eq!(plain.js_mem_gc_malloc_threshold_base_mb, 16);
        assert_eq!(plain.js_mem_gc_high_frequency_heap_growth_max, 150);
        assert_eq!(interactive.js_mem_gc_malloc_threshold_base_mb, 20);
        assert_eq!(
            interactive.js_mem_gc_high_frequency_heap_growth_max,
            interactive.js_mem_gc_low_frequency_heap_growth
        );
        assert_eq!(
            interactive.js_mem_gc_incremental_enabled,
            off.js_mem_gc_incremental_enabled
        );
    }

    #[test]
    fn compact_growth_does_not_set_a_heap_limit_or_change_gc_mode() {
        let original = servo::Preferences::default();
        let normal = super::heap_preferences(false);
        let compact = super::heap_preferences(true);
        assert_eq!(
            normal.js_mem_gc_low_frequency_heap_growth,
            original.js_mem_gc_low_frequency_heap_growth
        );
        assert!(
            compact.js_mem_gc_malloc_threshold_base_mb < normal.js_mem_gc_malloc_threshold_base_mb
        );
        assert_eq!(compact.js_mem_max, normal.js_mem_max);
        assert_eq!(
            compact.js_mem_gc_incremental_enabled,
            normal.js_mem_gc_incremental_enabled
        );
        assert_eq!(
            compact.js_mem_gc_compacting_enabled,
            normal.js_mem_gc_compacting_enabled
        );
    }
}

/// Opt-in diagnostics through Servo's existing asynchronous memory-report API.
/// No periodic timer, GC request or public JavaScript capability is installed.
pub struct Profiler {
    path: std::path::PathBuf,
    started: std::time::Instant,
    pending: bool,
    send: std::sync::mpsc::SyncSender<ProfileReply>,
    receive: std::sync::mpsc::Receiver<ProfileReply>,
}
type ProfileReply = (
    String,
    std::time::Instant,
    Result<servo::profile_traits::mem::MemoryReportResult, String>,
);
impl Profiler {
    pub fn new(started: std::time::Instant) -> Option<Self> {
        if std::env::var("WEBER_MEMORY_PROFILE").as_deref() != Ok("1") {
            return None;
        }
        let path = std::env::var_os("WEBER_TELEMETRY")?.into();
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        Some(Self {
            path,
            started,
            pending: false,
            send,
            receive,
        })
    }
    pub fn request(
        &mut self,
        servo: &servo::Servo,
        proxy: &winit::event_loop::EventLoopProxy<crate::host::Wake>,
        label: String,
    ) {
        if self.pending {
            return;
        }
        let send = self.send.clone();
        let wake = proxy.clone();
        let requested = std::time::Instant::now();
        let callback = servo_base::generic_channel::GenericCallback::new(
            move |result: Result<servo::profile_traits::mem::MemoryReportResult, _>| {
                // The engine callback only queues owned data and a wakeup. Formatting
                // and file I/O happen later, outside the profiler/router callback.
                if send
                    .try_send((
                        label.clone(),
                        requested,
                        result.map_err(|error| error.to_string()),
                    ))
                    .is_ok()
                {
                    let _ = wake.send_event(crate::host::Wake::MemoryReady);
                }
            },
        );
        match callback {
            Ok(callback) => {
                self.pending = true;
                servo.create_memory_report(callback);
            }
            Err(error) => crate::telemetry::write_event(
                &self.path,
                self.started,
                serde_json::json!({"stage":"memory-report-error", "message":error.to_string()}),
            ),
        }
    }
    pub fn deliver(&mut self) {
        if let Ok((label, requested, result)) = self.receive.try_recv() {
            self.pending = false;
            let data = match result {
                Ok(report) => {
                    serde_json::json!({"stage":"memory-report", "label":label, "durationMs":requested.elapsed().as_secs_f64()*1000.0, "report":report})
                }
                Err(error) => {
                    serde_json::json!({"stage":"memory-report-error", "label":label, "message":error})
                }
            };
            crate::telemetry::write_event(&self.path, self.started, data);
        }
    }
}
