use anyhow::{Result, anyhow, ensure};
use serde_json::Value;
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::Path,
};

pub const MAX_TEXT: usize = 262_144;
pub const MAX_PAYLOAD: usize = MAX_TEXT * 6 + 4096;

pub fn validate(request: &Value) -> Result<()> {
    match request["action"].as_str() {
        Some("open") => {}
        Some("save") => {
            ensure!(
                request["text"]
                    .as_str()
                    .is_some_and(|text| text.len() <= MAX_TEXT),
                "File text must be a string of at most 262144 UTF-8 bytes"
            );
            let name = request["name"]
                .as_str()
                .ok_or_else(|| anyhow!("Suggested file name required"))?;
            ensure!(
                !name.is_empty()
                    && name.len() <= 255
                    && !name.contains(['/', '\\', '\0'])
                    && !matches!(name, "." | ".."),
                "Invalid suggested file name"
            );
        }
        Some("pick" | "pick-file" | "pick-folder") => {
            if request["action"] == "pick" {
                ensure!(
                    request["name"].as_str().is_some_and(|name| {
                        if let Some(extension) = name.strip_prefix("*.") {
                            return !extension.is_empty()
                                && extension.len() <= 32
                                && extension.bytes().all(|byte| byte.is_ascii_alphanumeric());
                        }
                        !name.is_empty()
                            && name.len() <= 255
                            && !matches!(name, "." | "..")
                            && !name.contains(['/', '\\', '\0', '*', '?', '[', ']'])
                    }),
                    "Expected an exact file name or a single extension for the picker"
                );
            }
            ensure!(
                request["directory"].as_str().is_none_or(|directory| {
                    Path::new(directory).is_absolute() && !directory.contains('\0')
                }),
                "Invalid file picker starting directory"
            );
        }
        _ => return Err(anyhow!("Unknown file action")),
    }
    Ok(())
}
pub fn read_text(path: &Path) -> Result<String> {
    let mut options = OpenOptions::new();
    options.read(true);
    crate::platform::fs::read_regular_file(&mut options);
    let file = options.open(path)?;
    let metadata = file.metadata()?;
    ensure!(
        metadata.is_file() && !crate::platform::fs::is_redirect(&metadata),
        "Selected path is not a regular file"
    );
    let mut bytes = Vec::new();
    file.take(MAX_TEXT as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= MAX_TEXT, "File exceeds 262144 UTF-8 bytes");
    String::from_utf8(bytes).map_err(|_| anyhow!("File is not valid UTF-8"))
}
pub fn replace_text(path: &Path, text: &str, id: u64) -> Result<()> {
    ensure!(text.len() <= MAX_TEXT, "File exceeds 262144 UTF-8 bytes");
    let parent = path
        .parent()
        .ok_or_else(|| anyhow!("Selected file directory missing"))?;
    let previous = match fs::symlink_metadata(path) {
        Ok(meta) => {
            ensure!(
                meta.is_file() && !crate::platform::fs::is_redirect(&meta),
                "Selected destination is not a regular file"
            );
            Some(meta.permissions())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    let temporary = parent.join(format!(".weber-{}-{id}.tmp", std::process::id()));
    // Only remove a temporary file that this operation actually created.
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    crate::platform::fs::private_file(&mut options);
    let mut file = options.open(&temporary)?;
    let result = (|| -> Result<()> {
        file.write_all(text.as_bytes())?;
        if let Some(mode) = previous {
            file.set_permissions(mode)?;
        }
        file.sync_all()?;
        fs::rename(&temporary, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}
