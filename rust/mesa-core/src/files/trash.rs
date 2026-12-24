//! A file or folder moved to the Trash, from where the person can put it back.

use std::path::{Path, PathBuf};

use crate::cli::output::Failure;
use crate::shared::system::{System, here};

/// Finder's own call, so Put Back works, and with no permission to ask for.
const TRASH: &str = r#"ObjC.import('Foundation');
function run(argv) {
  const error = $();
  const url = $.NSURL.fileURLWithPath(argv[0]);
  if (!$.NSFileManager.defaultManager.trashItemAtURLResultingItemURLError(url, null, error))
    throw new Error(error.localizedDescription.js);
}"#;

pub fn trash(target: &str) -> Result<(), Failure> {
    let failed = |why: String| Failure::internal(format!("not moved to the Trash: {why}"));
    match here() {
        System::Mac => {
            let program = "/usr/bin/osascript";
            let args = ["-l", "JavaScript", "-e", TRASH, target];
            match crate::shared::process::exec(program, &args, 30, None) {
                Some(Ok(_)) => Ok(()),
                Some(Err(why)) => Err(failed(why)),
                None => Err(failed("no answer".into())),
            }
        }
        System::Linux => in_home(Path::new(target)).map_err(|e| failed(e.to_string())),
    }
}

/// The freedesktop.org home Trash: the item in `files`, and where it was in `info`.
fn in_home(target: &Path) -> std::io::Result<()> {
    let data = std::env::var_os("XDG_DATA_HOME").filter(|d| !d.is_empty());
    let home = std::env::var_os("HOME").unwrap_or_default();
    let data = data.map_or_else(|| PathBuf::from(home).join(".local/share"), PathBuf::from);
    let (files, infos) = (data.join("Trash/files"), data.join("Trash/info"));
    std::fs::create_dir_all(&files)?;
    std::fs::create_dir_all(&infos)?;
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    let from: String = url::form_urlencoded::byte_serialize(target.as_os_str().as_encoded_bytes())
        .collect::<String>()
        .replace("%2F", "/")
        .replace('+', "%20");
    let when = crate::shared::state::now_iso();
    let when = when.split('.').next().unwrap_or_default();
    let text = format!("[Trash Info]\nPath={from}\nDeletionDate={when}\n");
    for turn in 1.. {
        let own = if turn == 1 {
            name.to_string()
        } else {
            format!("{name}.{turn}")
        };
        // Left there by something that wrote no info file: the move below would replace it.
        if files.join(&own).symlink_metadata().is_ok() {
            continue;
        }
        let info = infos.join(format!("{own}.trashinfo"));
        // The info file claims the name, as the specification asks.
        match std::fs::File::create_new(&info) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            made => std::io::Write::write_all(&mut made?, text.as_bytes())?,
        }
        return std::fs::rename(target, files.join(&own)).inspect_err(|_| {
            let _ = std::fs::remove_file(&info);
        });
    }
    Ok(())
}
