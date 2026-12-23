//! The menu in the macOS menu bar, or in the Windows or Linux tray: the active Hub's activities,
//! also while the window, and with it the web app's connection, is hidden. The page tells which Hub
//! is active; [`connection`] follows it from here.

mod connection;
mod menu;

use std::sync::{Mutex, MutexGuard, PoisonError};

use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::plugin::{self, Plugin};
use tauri::tray::TrayIconBuilder;
use tauri::{include_image, AppHandle, Manager, State, Wry};
use tokio::sync::{mpsc, watch};

use crate::hub::Hubs;
use connection::Hub;
use menu::{Item, View};

const TRAY: &str = "hub";
const WINDOW: &str = "main";
/// Only its shape counts: macOS colours it to suit the menu bar. It is 22 points high there, so the
/// file holds the mark 18 points high, at twice the size for sharp screens.
const TEMPLATE_ICON: Image = include_image!("icons/tray.png");

pub struct Tray {
    hub: watch::Sender<Option<Hub>>,
    chosen: mpsc::UnboundedSender<String>,
    shown: Mutex<Shown>,
}

#[derive(Default)]
struct Shown {
    language: String,
    view: View,
    items: Vec<Item>,
}

impl Tray {
    fn shown(&self) -> MutexGuard<'_, Shown> {
        self.shown.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn plugin() -> impl Plugin<Wry> {
    // Not "tray": Tauri's own plugin of that name would take its place without a word.
    let plugin = plugin::Builder::<Wry>::new("hub-tray").setup(|app, _| {
        let (hub, active) = watch::channel(None);
        let (chosen, choices) = mpsc::unbounded_channel();
        app.manage(Tray {
            hub,
            chosen,
            shown: Mutex::default(),
        });
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let show = |view| {
                app.state::<Tray>().shown().view = view;
                redraw(&app);
            };
            connection::run(&app.state::<Hubs>(), active, choices, show).await;
        });
        Ok(())
    });
    // There, an app outlives its window, and its Dock icon brings the window back. Elsewhere,
    // closing the window quits the app, as Tauri does by itself.
    #[cfg(target_os = "macos")]
    let plugin = plugin
        .on_window_ready(|window| {
            let closed = window.clone();
            window.on_window_event(move |event| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = closed.hide();
                }
            });
        })
        .on_event(|app, event| {
            if let tauri::RunEvent::Reopen { .. } = event {
                open_window(app);
            }
        });
    plugin.build()
}

/// The active Hub, with the token the page has for it, and the language of the page. Both are only
/// kept in memory.
#[tauri::command]
pub fn tray_follow(app: AppHandle, tray: State<'_, Tray>, hub: Option<Hub>, language: String) {
    tray.shown().language = language;
    redraw(&app);
    tray.hub.send_if_modified(|active| {
        let other = *active != hub;
        *active = hub;
        other
    });
}

fn redraw(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let tray = handle.state::<Tray>();
        let mut shown = tray.shown();
        let items = menu::items(&shown.view, &shown.language);
        // An open menu closes, or stays as it was, when another takes its place.
        if items == shown.items {
            return;
        }
        match draw(&handle, &items) {
            Ok(()) => shown.items = items,
            Err(error) => eprintln!("could not draw the tray menu: {error}"),
        }
    });
}

fn draw(app: &AppHandle, items: &[Item]) -> tauri::Result<()> {
    let menu = Menu::new(app)?;
    for item in items {
        match item {
            Item::Note(text) => {
                menu.append(&MenuItem::new(app, text, false, None::<&str>)?)?;
            }
            Item::Separator => menu.append(&PredefinedMenuItem::separator(app)?)?,
            Item::Choice { id, text, ticked } => {
                menu.append(&CheckMenuItem::with_id(
                    app,
                    id,
                    text,
                    true,
                    *ticked,
                    None::<&str>,
                )?)?;
            }
            Item::Button { id, text } => {
                menu.append(&MenuItem::with_id(app, *id, text, true, None::<&str>)?)?;
            }
        }
    }
    if let Some(tray) = app.tray_by_id(TRAY) {
        return tray.set_menu(Some(menu));
    }
    let tray = TrayIconBuilder::with_id(TRAY)
        .menu(&menu)
        .on_menu_event(|app, event| choose(app, event.id().as_ref()));
    let tray = match app.default_window_icon() {
        Some(icon) if !cfg!(target_os = "macos") => tray.icon(icon.clone()).tooltip("Harmony-NG"),
        _ => tray.icon_templated(TEMPLATE_ICON),
    };
    tray.build(app).map(drop)
}

/// Also gets the choices made in the app's other menus.
fn choose(app: &AppHandle, id: &str) {
    match id {
        menu::OPEN => open_window(app),
        menu::QUIT => app.exit(0),
        _ => {
            let Some(activity) = menu::activity(id) else {
                return;
            };
            let tray = app.state::<Tray>();
            let _ = tray.chosen.send(activity.to_owned());
            // The system ticked it already: only the Hub says what runs.
            tray.shown().items.clear();
            redraw(app);
        }
    }
}

fn open_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

#[cfg(test)]
mod tests {
    /// `include_image!` lays the passes of an interlaced PNG one below the other.
    #[test]
    fn the_icon_is_not_interlaced() {
        const INTERLACE: usize = 28;
        assert_eq!(include_bytes!("../../icons/tray.png")[INTERLACE], 0);
    }
}
