//! Mesa's application menu. About and Check for Updates share their actions with Help and Settings.

use block2::RcBlock;
use objc2::{ClassType, MainThreadMarker};
use objc2_app_kit::{NSApplication, NSPanel, NSWindowWillCloseNotification};
use objc2_foundation::{NSNotificationCenter, NSObjectProtocol};
use tauri::menu::{Menu, MenuItem, MenuItemKind};
use tauri::{App, AppHandle};

use crate::{quit, updater};

const ABOUT: &str = "about";
const UPDATE: &str = "check-for-updates";
const QUIT: &str = "quit";

/// AppKit reads the icon, name, version and build from the running app's bundle.
#[tauri::command]
pub fn show_about(app: AppHandle) -> Result<(), String> {
    app.run_on_main_thread(|| {
        let Some(main) = MainThreadMarker::new() else {
            return;
        };
        let app = NSApplication::sharedApplication(main);
        if app.modalWindow().is_some() {
            return;
        }
        // The About panel may appear before AppKit assigns a key window.
        let visible_panels = || {
            app.windows()
                .iter()
                .filter(|w| w.isVisible() && w.isKindOfClass(NSPanel::class()))
                .collect::<Vec<_>>()
        };
        let before = visible_panels();
        app.orderFrontStandardAboutPanel(None);
        let Some(panel) = visible_panels().into_iter().find(|w| !before.contains(w)) else {
            return;
        };
        let center = NSNotificationCenter::defaultCenter();
        let close = RcBlock::new(move |_| {
            NSApplication::sharedApplication(main).stopModal();
        });
        // SAFETY: AppKit closes this panel on the main thread. Observe just this window,
        // synchronously, and unregister the returned token before dropping the block.
        unsafe {
            let observer = center.addObserverForName_object_queue_usingBlock(
                Some(NSWindowWillCloseNotification),
                Some(&panel),
                None,
                &close,
            );
            app.runModalForWindow(&panel);
            center.removeObserver((*observer).as_ref());
        }
    })
    .map_err(|error| error.to_string())
}

pub fn install(app: &App) -> tauri::Result<()> {
    let menu = Menu::default(app.handle())?;
    if let Some(MenuItemKind::Submenu(app_menu)) = menu.items()?.into_iter().next() {
        app_menu.remove_at(0)?;
        let about = MenuItem::with_id(app, ABOUT, "About Mesa", true, None::<&str>)?;
        app_menu.insert(&about, 0)?;
        let update = MenuItem::with_id(app, UPDATE, "Check for Updates…", true, None::<&str>)?;
        app_menu.insert(&update, 1)?;
        app_menu.remove_at(app_menu.items()?.len() - 1)?;
        let quit = MenuItem::with_id(app, QUIT, "Quit Mesa", true, Some("CmdOrCtrl+Q"))?;
        app_menu.append(&quit)?;
    }
    app.set_menu(menu)?;
    app.on_menu_event(|app, event| {
        if event.id() == ABOUT {
            if let Err(error) = show_about(app.clone()) {
                eprintln!("About Mesa: {error}");
            }
        } else if event.id() == UPDATE {
            tauri::async_runtime::spawn(updater::check_from_menu(app.clone()));
        } else if event.id() == QUIT {
            quit::ask(app);
        }
    });
    Ok(())
}
