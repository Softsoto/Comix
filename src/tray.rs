//! tray.rs - Icon in the notification area of Windows (MComix #130):
//! with "Minimize to the notification area", minimizing Comix hides its
//! window there; a click on the icon brings it back.

use std::sync::atomic::{AtomicIsize, Ordering};

use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[link(name = "user32")]
unsafe extern "system" {
    fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
    fn SetForegroundWindow(hwnd: isize) -> i32;
    fn IsWindowVisible(hwnd: isize) -> i32;
    fn IsIconic(hwnd: isize) -> i32;
}

const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const SW_RESTORE: i32 = 9;

/// The main window, set on the first frame.
static HWND: AtomicIsize = AtomicIsize::new(0);

pub fn set_hwnd(h: isize) {
    HWND.store(h, Ordering::Relaxed);
}

pub fn has_hwnd() -> bool {
    HWND.load(Ordering::Relaxed) != 0
}

/// Show the main window again and put it in front.
pub fn show_window() {
    let h = HWND.load(Ordering::Relaxed);
    if h != 0 {
        // SAFETY: plain Win32 calls on our own top-level window.
        unsafe {
            ShowWindow(h, SW_SHOW);
            ShowWindow(h, SW_RESTORE);
            SetForegroundWindow(h);
        }
    }
}

pub fn hide_window() {
    let h = HWND.load(Ordering::Relaxed);
    if h != 0 {
        // SAFETY: as above.
        unsafe {
            ShowWindow(h, SW_HIDE);
        }
    }
}

pub fn window_visible() -> bool {
    let h = HWND.load(Ordering::Relaxed);
    // SAFETY: as above.
    h == 0 || unsafe { IsWindowVisible(h) != 0 }
}

pub enum TrayMsg {
    Show,
    Quit,
}

pub struct Tray {
    _icon: TrayIcon,
    /// The watcher thread runs while this is true.
    active: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl Tray {
    pub fn new(ctx: egui::Context, tx: crossbeam_channel::Sender<TrayMsg>, show_label: &str, quit_label: &str) -> Option<Tray> {
        let show = MenuItem::new(show_label, true, None);
        let quit = MenuItem::new(quit_label, true, None);
        let menu = Menu::new();
        menu.append(&show).ok()?;
        menu.append(&quit).ok()?;
        let (show_id, quit_id) = (show.id().clone(), quit.id().clone());
        let ic = crate::icons::app_icon_data();
        let icon = tray_icon::Icon::from_rgba(ic.rgba.clone(), ic.width, ic.height).ok()?;
        let built = TrayIconBuilder::new().with_icon(icon).with_tooltip("Comix").with_menu(Box::new(menu)).with_menu_on_left_click(false).build().ok()?;
        // The handlers run while the window is hidden (no frames then), so
        // they bring the window back themselves before waking the app.
        let (c1, t1) = (ctx.clone(), tx.clone());
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } | TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } = e {
                show_window();
                let _ = t1.send(TrayMsg::Show);
                c1.request_repaint();
            }
        }));
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            show_window();
            let _ = tx.send(if e.id == quit_id { TrayMsg::Quit } else { TrayMsg::Show });
            let _ = &show_id;
            ctx.request_repaint();
        })));
        // A minimized window gets no frames, so a small thread hides it.
        let active = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let a = active.clone();
        let _ = std::thread::Builder::new().name("comix-tray".into()).spawn(move || {
            while a.load(Ordering::Relaxed) {
                let h = HWND.load(Ordering::Relaxed);
                // SAFETY: plain Win32 calls on our own top-level window.
                if h != 0 && unsafe { IsIconic(h) != 0 && IsWindowVisible(h) != 0 } {
                    hide_window();
                }
                std::thread::sleep(std::time::Duration::from_millis(150));
            }
        });
        Some(Tray { _icon: built, active })
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.active.store(false, Ordering::Relaxed);
        TrayIconEvent::set_event_handler(None::<fn(TrayIconEvent)>);
        MenuEvent::set_event_handler(None);
        show_window();
    }
}
