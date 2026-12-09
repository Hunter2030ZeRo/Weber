use anyhow::{Result, anyhow, ensure};
use serde_json::Value;
use windows::{
    Win32::{
        Foundation::HWND,
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    },
    core::{HSTRING, PCWSTR, w},
};

use crate::platform::requests::Requests;

static REQUESTS: Requests<8> = Requests::new();

pub fn submit(owner: u64, request: Value, parent: String) -> Result<Value> {
    ensure!(
        request["action"] == "open",
        "System operation unavailable on Windows"
    );
    ensure!(
        request.get("ask").is_none_or(Value::is_boolean),
        "URL chooser ask must be boolean"
    );
    ensure!(
        request["ask"] != true,
        "Windows uses the configured default URL handler"
    );
    let text = request["url"]
        .as_str()
        .ok_or_else(|| anyhow!("URL required"))?;
    ensure!(
        text.len() <= 8192 && !text.chars().any(char::is_control),
        "Invalid URL"
    );
    let url = url::Url::parse(text)?;
    ensure!(
        matches!(url.scheme(), "http" | "https" | "mailto")
            && (url.scheme() == "mailto" || url.host_str().is_some())
            && url.username().is_empty()
            && url.password().is_none(),
        "Invalid external URL"
    );
    let hwnd = parent.parse::<isize>()?;
    REQUESTS.spawn(owner, "WeberSystem", move |cancelled| {
        ensure!(
            !cancelled.load(std::sync::atomic::Ordering::Acquire),
            "URL request cancelled"
        );
        open(hwnd, url.as_str())?;
        Ok(Value::Bool(true))
    })
}

#[expect(
    unsafe_code,
    reason = "Pass only a validated URL as a single ShellExecute argument"
)]
fn open(hwnd: isize, url: &str) -> Result<()> {
    let _apartment = super::files::Apartment::initialize()?;
    let url = HSTRING::from(url);
    // SAFETY: All string pointers live through the call and the parent is the
    // host's window. The shell receives no separate arguments or working directory.
    let status = unsafe {
        ShellExecuteW(
            Some(HWND(hwnd as _)),
            w!("open"),
            &url,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    ensure!(
        status.0 as isize > 32,
        "Windows could not open the URL ({})",
        status.0 as isize
    );
    Ok(())
}

pub fn poll(owner: u64, request: &Value) -> Result<Value> {
    REQUESTS.poll(owner, request)
}
pub fn cancel(owner: u64, request: &Value) -> Result<()> {
    REQUESTS.cancel(owner, request)
}
pub fn close_window(owner: u64) {
    REQUESTS.close_window(owner);
}
pub fn shutdown() {
    REQUESTS.shutdown();
}
