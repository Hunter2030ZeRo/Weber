use anyhow::{Result, anyhow, ensure};
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSString, NSURL};
use serde_json::Value;

use crate::platform::requests::Requests;

static REQUESTS: Requests<8> = Requests::new();

pub fn submit(owner: u64, request: Value, _parent: String) -> Result<Value> {
    ensure!(
        request["action"] == "open",
        "System operation unavailable on macOS"
    );
    ensure!(
        request.get("ask").is_none_or(Value::is_boolean),
        "URL chooser ask must be boolean"
    );
    ensure!(
        request["ask"] != true,
        "macOS uses the configured default URL handler"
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
    let url = NSURL::URLWithString(&NSString::from_str(url.as_str()))
        .ok_or_else(|| anyhow!("macOS could not parse the URL"))?;
    REQUESTS.complete(owner, || {
        ensure!(
            NSWorkspace::sharedWorkspace().openURL(&url),
            "macOS could not open the URL"
        );
        Ok(Value::Bool(true))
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
