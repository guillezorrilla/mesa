//! What the Mac does with a file of a checkout: shows it in Finder, opens it in its default app, or
//! puts it on the clipboard.

use crate::cli::output::Failure;
use crate::projects::files::Want;
use crate::shared::system::needs_mac;

const COPY: &str = r#"ObjC.import('AppKit');
function run(argv) {
  const board = $.NSPasteboard.generalPasteboard;
  if (argv[0] === 'image') {
    const image = $.NSImage.alloc.initWithContentsOfFile(argv[1]);
    if (image.isNil()) throw new Error('this Mac cannot read it as an image');
    board.clearContents;
    board.setDataForType(image.TIFFRepresentation, $.NSPasteboardTypeTIFF);
    return;
  }
  board.clearContents;
  board.writeObjects($([$.NSURL.fileURLWithPath(argv[1])]));
}"#;

/// Files whose app runs what they say, or follows them to something else, with no permission to run.
const RUN_BY_THEIR_APP: [&str; 8] = [
    "terminal", "command", "tool", "jar", "inetloc", "fileloc", "webloc", "shortcut",
];

pub fn reveal(root: &str, path: &str) -> Result<(), Failure> {
    needs_mac("Finder")?;
    let target = super::target(root, path, Want::Any)?;
    ran("/usr/bin/open", &["-R", &target], path)
}

/// Opens it in the app macOS has for its kind; a program is refused, since opening one runs it.
pub fn launch(root: &str, path: &str) -> Result<(), Failure> {
    use std::os::unix::fs::PermissionsExt;
    needs_mac("Opening a file in its app")?;
    let target = super::target(root, path, Want::File)?;
    let extension = path.rsplit('.').next().unwrap_or_default().to_lowercase();
    let runs = RUN_BY_THEIR_APP.contains(&extension.as_str())
        || std::fs::metadata(&target).is_ok_and(|m| m.permissions().mode() & 0o111 != 0);
    if runs {
        let why = format!("{path} is a program: opening it would run it");
        return Err(Failure::usage(why));
    }
    ran("/usr/bin/open", &[&target], path)
}

/// The file itself on the clipboard, or with `image` its picture.
pub fn copy(root: &str, path: &str, image: bool) -> Result<(), Failure> {
    needs_mac("The clipboard")?;
    let target = super::target(root, path, if image { Want::File } else { Want::Any })?;
    let what = if image { "image" } else { "file" };
    let args = ["-l", "JavaScript", "-e", COPY, what, &target];
    ran("/usr/bin/osascript", &args, path)
}

fn ran(program: &str, args: &[&str], path: &str) -> Result<(), Failure> {
    match crate::shared::process::run(program, args, 10) {
        Some(ran) if ran.ok => Ok(()),
        ran => {
            let why = ran.as_ref().and_then(|r| r.detail()).unwrap_or("no answer");
            Err(Failure::internal(format!("{path}: {why}")))
        }
    }
}
