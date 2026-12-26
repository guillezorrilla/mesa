//! Quit from the app menu, and Command Q: it closes the window, so what the page asks before it closes
//! (useCloseGuard: files not saved, the quit question, the backup) comes first. A page with no guard yet
//! lets the window close at once; one that does not answer leaves the choice to a native question.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tauri::{AppHandle, Manager, State, Window, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

const MAIN: &str = "main";
/// How long the page has to say it heard the close.
const HEARS_WITHIN: Duration = Duration::from_secs(3);

/// Which close waits for the page to say it heard it; 0 is none.
#[derive(Default)]
pub struct Closing {
    waiting: AtomicU64,
    last: AtomicU64,
}

impl Closing {
    /// Starts a wait and says which it is; none when one is under way.
    fn start(&self) -> Option<u64> {
        let id = self.last.fetch_add(1, Ordering::SeqCst) + 1;
        self.waiting
            .compare_exchange(0, id, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
            .then_some(id)
    }

    fn heard(&self) {
        self.waiting.store(0, Ordering::SeqCst);
    }

    /// Ends the wait `id`; false when it was heard, whatever waits now.
    fn unheard(&self, id: u64) -> bool {
        self.waiting
            .compare_exchange(id, 0, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }
}

/// Closes the window as its red button does, in front, where its questions can be seen.
pub fn ask(app: &AppHandle) {
    let Some(window) = app.get_window(MAIN) else {
        return app.exit(0);
    };
    let _ = window.unminimize();
    let _ = window.set_focus();
    if window.close().is_err() {
        app.exit(0);
    }
}

/// Hears every close of the window: one the page does not answer asks here instead.
pub fn watch(window: &Window, event: &WindowEvent) {
    let asked = matches!(event, WindowEvent::CloseRequested { .. }) && window.label() == MAIN;
    if !asked {
        return;
    }
    let Some(id) = window.state::<Closing>().start() else {
        return;
    };
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(HEARS_WITHIN).await;
        if app.state::<Closing>().unheard(id) {
            quit_anyway(&app);
        }
    });
}

/// The page heard the close, and asks what it has to.
#[tauri::command]
pub fn close_heard(closing: State<'_, Closing>) {
    closing.heard();
}

fn quit_anyway(app: &AppHandle) {
    let handle = app.clone();
    app.dialog()
        .message("Mesa's window does not answer. If you quit now, file edits that are not saved are lost.")
        .title("Quit Mesa?")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Quit Mesa".into(),
            "Wait".into(),
        ))
        .show(move |quit| {
            if quit {
                handle.exit(0);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::Closing;

    #[test]
    fn a_close_waits_once_until_the_page_hears_it() {
        let closing = Closing::default();
        let first = closing.start().unwrap();
        // Command Q again while it waits starts no second question.
        assert!(closing.start().is_none());
        closing.heard();
        // The first one's time is up while the next waits: that one still has its own.
        let next = closing.start().unwrap();
        assert!(!closing.unheard(first));
        assert!(closing.unheard(next));
        assert!(!closing.unheard(next));
    }
}
