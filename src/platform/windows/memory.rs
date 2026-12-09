use std::time::Instant;
use windows_sys::Win32::{
    Foundation::FILETIME,
    System::Threading::{GetCurrentThread, GetThreadTimes},
};

pub(crate) const RECLAIM_POLICY: &str = "none";

pub(crate) struct Reclaimer;
impl Reclaimer {
    pub(crate) fn new(_: Instant) -> Self {
        Self
    }

    pub(crate) fn schedule(&mut self) {}
}

#[expect(
    unsafe_code,
    reason = "GetThreadTimes writes into four initialized FILETIMEs"
)]
pub(crate) fn thread_cpu_ms() -> f64 {
    let [mut created, mut exited, mut kernel, mut user] = [FILETIME::default(); 4];
    // SAFETY: All output addresses are initialized, aligned and distinct.
    if unsafe {
        GetThreadTimes(
            GetCurrentThread(),
            &mut created,
            &mut exited,
            &mut kernel,
            &mut user,
        )
    } == 0
    {
        return f64::NAN;
    }
    let ticks =
        |value: FILETIME| (u64::from(value.dwHighDateTime) << 32) | u64::from(value.dwLowDateTime);
    (ticks(kernel) + ticks(user)) as f64 / 10_000.0
}
