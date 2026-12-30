//! Text the page saves as a file. The main window has no download handler, so wry cancels a page's own
//! `<a download>` without a word.

use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::path::Path;

use tauri::{AppHandle, Manager};

/// Writes `text` to a new file in Downloads and returns the name it got.
#[tauri::command]
pub async fn download_save(app: AppHandle, name: String, text: String) -> Result<String, String> {
    let folder = app.path().download_dir().map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || save(&folder, &name, &text))
        .await
        .map_err(|e| e.to_string())?
}

/// A file already there is left alone: the new one gets a number, as a browser gives it.
fn save(folder: &Path, name: &str, text: &str) -> Result<String, String> {
    if Path::new(name).file_name() != Some(name.as_ref()) {
        return Err("the file name is not valid".into());
    }
    let (stem, extension) = name.split_at(name.rfind('.').unwrap_or(name.len()));
    for n in 0..1000 {
        let name = match n {
            0 => name.to_string(),
            _ => format!("{stem} ({n}){extension}"),
        };
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(folder.join(&name))
        {
            Ok(mut file) => {
                file.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
                return Ok(name);
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Err(format!("Downloads has too many files named {name}"))
}

#[cfg(test)]
mod tests {
    use super::save;

    #[test]
    fn a_saved_file_never_replaces_another_or_leaves_its_folder() {
        let folder = std::env::temp_dir().join(format!("mesa-downloads-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(save(&folder, "request.sh", "one").unwrap(), "request.sh");
        assert_eq!(
            save(&folder, "request.sh", "two").unwrap(),
            "request (1).sh"
        );
        let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
        assert_eq!(
            (read("request.sh"), read("request (1).sh")),
            ("one".into(), "two".into())
        );
        for name in ["", "..", "../request.sh", "/tmp/request.sh"] {
            assert!(save(&folder, name, "no").is_err(), "{name}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
