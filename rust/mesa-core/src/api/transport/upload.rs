//! The definition supplies labels only. Each upload carries its own bytes on stdin.
use super::request::MAX_BODY;
use crate::api::{BodyDraft, Mode, sensitive};
use crate::shared::{formats::base64url, state};
use serde::Deserialize;
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::process::Command;

const STALE: &str = "Choose each enabled file again for this request.";
const LARGE: &str = "The complete upload must fit within 1 MiB.";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::api) struct Selection {
    index: Option<usize>,
    key: Option<String>,
    name: String,
    base64: String,
}

pub(super) struct Upload {
    pub bytes: Vec<u8>,
    boundary: Option<String>,
}

fn parameter(value: &str) -> Result<String, String> {
    if value.trim().is_empty() || value.chars().any(char::is_control) {
        return Err("Use nonempty field and file names without control characters.".into());
    }
    Ok(value.replace('\\', "\\\\").replace('"', "%22"))
}

impl Selection {
    fn append(
        &self,
        index: Option<usize>,
        key: Option<&str>,
        name: &str,
        bytes: &mut Vec<u8>,
        private: &mut Vec<String>,
    ) -> Result<(), String> {
        if self.index != index
            || self.key.as_deref() != key
            || self.name != name
            || name.contains(['/', '\\'])
            || matches!(name, "." | "..")
        {
            return Err(STALE.into());
        }
        let filename = parameter(name)?;
        if index.is_some() {
            write!(
                bytes,
                "; filename=\"{filename}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
            )
            .unwrap();
        }
        if self.base64.len() > MAX_BODY.div_ceil(3) * 4 {
            return Err(LARGE.into());
        }
        let data = base64url::from_standard(&self.base64).ok_or("Invalid base64 file data.")?;
        if data.len() + bytes.len() > MAX_BODY {
            return Err(LARGE.into());
        }
        private.push(name.to_owned());
        private.push(self.base64.clone());
        private.push(String::from_utf8_lossy(&data).into_owned());
        bytes.extend(data);
        Ok(())
    }
}

impl Upload {
    pub fn build(
        draft: &BodyDraft,
        files: &[Selection],
        private: &mut Vec<String>,
        expand: impl Fn(&str) -> Result<String, String>,
    ) -> Result<Self, String> {
        let mut bytes = Vec::new();
        let mut selections = files.iter();
        let boundary = if matches!(draft.mode, Mode::Binary) {
            selections.next().ok_or(STALE)?.append(
                None,
                None,
                draft.file.as_deref().ok_or(STALE)?,
                &mut bytes,
                private,
            )?;
            None
        } else {
            let boundary = state::uuid().ok_or("Cannot create a multipart boundary.")?;
            for (index, part) in draft
                .multipart
                .iter()
                .flatten()
                .enumerate()
                .filter(|(_, p)| p.enabled)
            {
                let key = expand(&part.key)?;
                let name = parameter(&key)?;
                write!(
                    bytes,
                    "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\""
                )
                .unwrap();
                if part.file == Some(true) {
                    selections.next().ok_or(STALE)?.append(
                        Some(index),
                        Some(&part.key),
                        &part.value,
                        &mut bytes,
                        private,
                    )?;
                } else {
                    let value = expand(&part.value)?;
                    write!(bytes, "\r\n\r\n{value}").unwrap();
                    if sensitive(&key) {
                        private.push(value);
                    }
                }
                bytes.extend_from_slice(b"\r\n");
                if bytes.len() > MAX_BODY {
                    return Err(LARGE.into());
                }
            }
            if bytes.is_empty() {
                return Err("Enable a form-data field before sending.".into());
            }
            write!(bytes, "--{boundary}--\r\n").unwrap();
            Some(boundary)
        };
        if selections.next().is_some() {
            return Err(STALE.into());
        }
        if bytes.len() > MAX_BODY {
            return Err(LARGE.into());
        }
        Ok(Self { bytes, boundary })
    }

    pub fn pipe(&self, command: &mut Command, config: &mut String) -> Result<(), String> {
        let (reader, mut writer) = std::io::pipe().map_err(|_| "Cannot open the upload pipe.")?;
        if let Some(boundary) = &self.boundary {
            config.push_str(&format!(
                "header = \"Content-Type: multipart/form-data; boundary={boundary}\"\n"
            ));
        }
        config.push_str(&format!(
            "data-binary = \"@/dev/fd/{}\"\n",
            reader.as_raw_fd()
        ));
        // SAFETY: only async-signal-safe fcntl runs after fork. Only curl inherits this reader.
        unsafe {
            command.pre_exec(move || {
                if libc::fcntl(reader.as_raw_fd(), libc::F_SETFD, 0) == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let bytes = self.bytes.clone();
        std::thread::spawn(move || {
            // curl may exit early on cancellation, closing the pipe.
            let _ = writer.write_all(&bytes);
        });
        Ok(())
    }
}
