pub(crate) const RECLAIM_POLICY: &str = "none";

pub(crate) struct Reclaimer;

impl Reclaimer {
    pub(crate) fn new(_: std::time::Instant) -> Self {
        Self
    }
    pub(crate) fn schedule(&mut self) {}
}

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
