#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! Comix - Comic Book Viewer, revived in Rust.
//!
//! Copyright (C) 2005-2009 Pontus Ekberg (original Comix)
//! Copyright (C) 2026 Sebastian Sotomontes (Rust revival)
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version.

#![allow(dead_code)]

mod app;
mod archive;
mod bookmarks;
mod dialogs;
mod filehandler;
mod gtk;
mod i18n;
mod icons;
mod imageops;
mod library;
mod librarywin;
mod menu;
mod openwith;
mod prefs;
mod secrets;
mod comicinfo;
mod instance;
#[cfg(windows)]
mod tray;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_new;
#[cfg(test)]
mod tests_52;
mod thumbnail;

use std::path::PathBuf;
use std::sync::Arc;

use egui::{vec2, Color32, FontData, FontDefinitions, FontFamily};

const HELP: &str = "Usage:
  comix [OPTION...] [PATH]

View images and comic book archives.

Options:
  -h, --help              Show this help and exit.
  -f, --fullscreen        Start the application in fullscreen mode.
  -l, --library           Show the library on startup.";

/// Fonts of the operating system used for glyphs DejaVu lacks (CJK).
fn system_cjk_fonts() -> Vec<PathBuf> {
    let c: &[&str] = if cfg!(windows) {
        &["msyh.ttc", "msgothic.ttc", "malgun.ttf"]
    } else {
        &[
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
        ]
    };
    let dir = if cfg!(windows) { PathBuf::from(std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into())).join("Fonts") } else { PathBuf::new() };
    c.iter().map(|f| dir.join(f)).filter(|p| p.is_file()).collect()
}

fn setup_style(ctx: &egui::Context) {
    let mut f = FontDefinitions::default();
    let fonts: [(&str, &'static [u8]); 4] = [
        ("dejavu", include_bytes!("../assets/fonts/DejaVuSans.ttf")),
        ("dejavu-bold", include_bytes!("../assets/fonts/DejaVuSans-Bold.ttf")),
        ("dejavu-italic", include_bytes!("../assets/fonts/DejaVuSans-Oblique.ttf")),
        ("dejavu-mono", include_bytes!("../assets/fonts/DejaVuSansMono.ttf")),
    ];
    for (n, d) in fonts {
        f.font_data.insert(n.into(), Arc::new(FontData::from_static(d)));
    }
    let mut fallback = vec!["dejavu".to_string()];
    for (i, p) in system_cjk_fonts().into_iter().enumerate() {
        if let Ok(d) = std::fs::read(p) {
            f.font_data.insert(format!("cjk{i}"), Arc::new(FontData::from_owned(d)));
            fallback.push(format!("cjk{i}"));
        }
    }
    for (fam, main) in [
        (FontFamily::Proportional, "dejavu"),
        (FontFamily::Name("Bold".into()), "dejavu-bold"),
        (FontFamily::Name("Italic".into()), "dejavu-italic"),
        (FontFamily::Monospace, "dejavu-mono"),
    ] {
        let mut v = vec![main.to_string()];
        v.extend(fallback.iter().filter(|x| *x != main).cloned());
        f.families.insert(fam, v);
    }
    ctx.set_fonts(f);
    ctx.set_theme(egui::Theme::Light);
    // Ctrl+plus/minus/0 belong to Comix (zoom of the page), not to egui.
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.all_styles_mut(|s| {
        s.override_font_id = Some(gtk::font());
        s.spacing.item_spacing = vec2(6.0, 4.0);
        let v = &mut s.visuals;
        v.override_text_color = Some(gtk::FG);
        v.window_fill = gtk::TOOLTIP_BG;
        v.window_stroke = egui::Stroke::new(1.0, Color32::BLACK);
        v.popup_shadow = egui::Shadow::NONE;
        v.menu_corner_radius = egui::CornerRadius::ZERO;
        v.selection.bg_fill = gtk::SEL_BG;
        v.disabled_alpha = 1.0;
    });
}

fn main() -> eframe::Result {
    let (mut fullscreen, mut show_library, mut path) = (false, false, None::<PathBuf>);
    for a in std::env::args_os().skip(1) {
        match a.to_string_lossy().as_ref() {
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            "-f" | "--fullscreen" => fullscreen = true,
            "-l" | "--library" => show_library = true,
            _ => path = path.or(Some(PathBuf::from(a))),
        }
    }
    let mut prefs = prefs::Prefs::load();
    let lang = i18n::init(&prefs.language);
    let mut page = 1;
    // "Save and quit" reopens the book where it was left, once.
    let saved = std::mem::take(&mut prefs.previous_quit_was_quit_and_save);
    // A directory opens its first image.
    if let Some(d) = path.clone().filter(|p| p.is_dir()) {
        let mut v: Vec<PathBuf> = std::fs::read_dir(&d).map(|r| r.flatten().map(|e| e.path()).filter(|p| filehandler::is_image_file(p)).collect()).unwrap_or_default();
        v.sort_by(|a, b| archive::alphanumeric_cmp(&a.to_string_lossy(), &b.to_string_lossy()));
        path = v.into_iter().next().or(Some(d));
    }
    // Only one window: hand the file to the Comix already open.
    if prefs.single_instance && instance::send_to_running(path.as_deref(), page) {
        return Ok(());
    }
    if path.is_none() && (prefs.auto_load_last_file || saved) && !prefs.path_to_last_file.is_empty() {
        path = Some(PathBuf::from(&prefs.path_to_last_file));
        page = prefs.page_of_last_file as i64;
    }
    let size = if prefs.window_width > 100.0 { vec2(prefs.window_width, prefs.window_height) } else { app::default_window_size(None).max(vec2(620.0, 700.0)) };
    let mut vp = egui::ViewportBuilder::default()
        .with_title("Comix")
        .with_app_id("comix")
        .with_inner_size(size)
        .with_min_inner_size(vec2(300.0, 300.0))
        .with_icon(icons::app_icon_data());
    if let (Some(x), Some(y)) = (prefs.window_x, prefs.window_y) {
        vp = vp.with_position(egui::pos2(x, y));
    }
    let opts = eframe::NativeOptions { viewport: vp, persist_window: false, ..Default::default() };
    eframe::run_native(
        "Comix",
        opts,
        Box::new(move |cc| {
            setup_style(&cc.egui_ctx);
            Ok(Box::new(app::App::new(&cc.egui_ctx, prefs, lang, path, page, fullscreen, show_library)))
        }),
    )
}
