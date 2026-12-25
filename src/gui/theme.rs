//! Colors, fonts and icons shared by the whole window.

use std::borrow::Cow;
use std::rc::Rc;

use anyhow::{Context, Result};
use gpui::{Anchor, App, AssetSource, Pixels, SharedString, px};
use gpui_component::{Theme, ThemeSet};
use gpui_kit_assets::Assets;

pub const COMMAND: Pixels = px(18.);
pub const SECTION: Pixels = px(14.);
pub const BODY: Pixels = px(13.);
pub const SECONDARY: Pixels = px(12.);

const LINUX_FONTS: [&str; 3] = ["Inter", "Noto Sans", "DejaVu Sans"];

gpui_kit_assets::icon_assets!(
    ExtraIcons,
    [
        Save,
        Trash,
        ClipboardPaste,
        FileInput,
        NotebookPen,
        Braces,
        Code,
        Timer,
        Variable,
        BookmarkPlus,
        ListChecks,
        CopyPlus,
        CornerDownRight,
        Cookie,
        ChevronsDownUp,
        FlaskConical,
        Folders,
        ListPlus
    ]
);

/// The icons that the components need, and those that only this window uses.
pub struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match ExtraIcons.load(path)? {
            Some(icon) => Ok(Some(icon)),
            None => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut icons = ExtraIcons.list(path)?;
        icons.extend(Assets.list(path)?);
        Ok(icons)
    }
}

pub fn install(cx: &mut App) -> Result<()> {
    let mut themes: ThemeSet = serde_json::from_str(include_str!("theme.json")).context("theme.json")?;
    let font = interface_font(cx);
    for theme in &mut themes.themes {
        theme.font_family = font.clone();
    }
    Theme::update(cx, |current| {
        for theme in themes.themes {
            let slot = if theme.mode.is_dark() { &mut current.dark_theme } else { &mut current.light_theme };
            *slot = Rc::new(theme);
        }
        current.notification.placement = Anchor::BottomRight;
    });
    Ok(())
}

/// `None` keeps the font of the system, which is the right one on macOS.
fn interface_font(cx: &App) -> Option<SharedString> {
    if cfg!(target_os = "macos") {
        return None;
    }
    let installed = cx.text_system().all_font_names();
    let font = LINUX_FONTS.into_iter().find(|font| installed.iter().any(|name| name == font));
    font.map(SharedString::from)
}
