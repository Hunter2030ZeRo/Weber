use anyhow::{Result, anyhow, ensure};
use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
use objc2_foundation::NSString;
use serde_json::{Value, json};

use crate::platform::requests::Requests;

const MAX_TEXT: usize = 262_144;
static REQUESTS: Requests<16> = Requests::new();

#[expect(
    unsafe_code,
    reason = "Read the framework's static Unicode pasteboard type"
)]
fn text_type() -> &'static NSString {
    // SAFETY: AppKit keeps this immutable type string alive for the process.
    unsafe { NSPasteboardTypeString }
}

fn read() -> Result<String> {
    let pasteboard = NSPasteboard::generalPasteboard();
    let text = pasteboard.stringForType(text_type());
    let Some(text) = text else {
        return Ok(String::new());
    };
    ensure!(
        text.length() <= MAX_TEXT,
        "Clipboard text exceeds {MAX_TEXT} UTF-8 bytes"
    );
    let text = text.to_string();
    ensure!(
        text.len() <= MAX_TEXT,
        "Clipboard text exceeds {MAX_TEXT} UTF-8 bytes"
    );
    Ok(text)
}

fn replace(text: Option<&str>) -> Result<Value> {
    let text = text
        .map(|text| {
            ensure!(
                text.len() <= MAX_TEXT,
                "Clipboard text exceeds {MAX_TEXT} UTF-8 bytes"
            );
            ensure!(!text.contains('\0'), "Clipboard text must not contain NUL");
            Ok::<_, anyhow::Error>(NSString::from_str(text))
        })
        .transpose()?;
    let pasteboard = NSPasteboard::generalPasteboard();
    let _ = pasteboard.clearContents();
    if let Some(text) = text {
        ensure!(
            pasteboard.setString_forType(&text, text_type()),
            "Could not write clipboard text"
        );
    }
    Ok(Value::Null)
}

pub fn submit(owner: u64, request: Value) -> Result<Value> {
    REQUESTS.complete(owner, || match request["action"].as_str() {
        Some("read") => Ok(json!(read()?)),
        Some("write") => replace(Some(
            request["text"]
                .as_str()
                .ok_or_else(|| anyhow!("Clipboard text must be a string"))?,
        )),
        Some("clear") => replace(None),
        _ => Err(anyhow!("Unknown clipboard action")),
    })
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

pub fn browser(owner: u64, contents: Option<String>, request: Option<servo::StringRequest>) {
    let result = if super::parent_window(owner).is_none() {
        Err(anyhow!("Clipboard window is closed"))
    } else {
        match contents {
            Some(text) => replace(Some(&text)).map(|_| String::new()),
            None => read(),
        }
    };
    match (request, result) {
        (Some(request), Ok(value)) => request.success(value),
        (Some(request), Err(error)) => request.failure(error.to_string()),
        (None, Err(error)) => log::warn!("Browser clipboard: {error}"),
        (None, Ok(_)) => {}
    }
}

pub fn browser_clear(owner: u64) {
    if super::parent_window(owner).is_some()
        && let Err(error) = replace(None)
    {
        log::warn!("Browser clipboard: {error}");
    }
}
