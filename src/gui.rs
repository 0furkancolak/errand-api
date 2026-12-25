//! The window. It uses the same store, transport and conversions as the command line.

mod answer_view;
mod capsule;
mod command_line;
mod draft;
mod editor;
mod environment;
mod exchange;
mod file_dialog;
mod json_tree;
mod keys;
mod notebook;
mod query;
mod request_list;
mod rows;
mod screen;
mod theme;
mod view;
mod workbench;

use anyhow::Result;
use gpui::{
    App, AppContext, Entity, Menu, MenuItem, TitlebarOptions, Window, WindowBounds, WindowOptions, actions,
    px, size,
};
use gpui_component::{Root, Theme};

use self::workbench::Workbench;
use crate::cli::SendOptions;
use crate::workspace::Workspace;

actions!(
    errand_api,
    [
        Send,
        CancelSending,
        RunChapter,
        Save,
        NewCell,
        DuplicateCell,
        DeleteCell,
        FocusCommand,
        LeaveCommand,
        FirstMatch,
        PreviousMatch,
        NextMatch,
        PreviousCell,
        NextCell,
        PreviousChapter,
        NextChapter,
        NextEnvironment,
        SearchAnswer,
        ToggleMargin,
        CloseWindow,
        Quit,
    ]
);

pub fn run(workspace: Workspace, options: SendOptions) -> Result<()> {
    screen::check()?;
    gpui_platform::application().with_assets(theme::Icons).run(move |cx: &mut App| {
        gpui_component::init(cx);
        if let Err(error) = theme::install(cx) {
            eprintln!("warning: using the standard colors: {error:#}");
        }
        cx.bind_keys(keys::bindings());
        quit_with_the_window(cx);
        open_window(workspace, options, cx);
        cx.activate(true);
    });
    Ok(())
}

fn quit_with_the_window(cx: &mut App) {
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
    // macOS shows these in the menu bar and needs the menu for Cmd+Q.
    cx.set_menus([Menu::new("errand-api").items([
        MenuItem::action("New Cell", NewCell),
        MenuItem::action("Save", Save),
        MenuItem::action("Send", Send),
        MenuItem::action("Run Chapter", RunChapter),
        MenuItem::separator(),
        MenuItem::action("Close Window", CloseWindow),
        MenuItem::action("Quit", Quit),
    ])]);
}

fn open_window(workspace: Workspace, options: SendOptions, cx: &mut App) {
    let window_options = WindowOptions {
        titlebar: Some(TitlebarOptions { title: Some("errand-api".into()), ..Default::default() }),
        window_min_size: Some(size(px(640.), px(500.))),
        window_bounds: Some(WindowBounds::centered(None, size(px(1240.), px(820.)), cx)),
        app_id: Some("errand-api".to_owned()),
        ..Default::default()
    };
    let opened = cx.open_window(window_options, move |window, cx| {
        Theme::sync_system_appearance(Some(window), cx);
        let workbench = cx.new(|cx| Workbench::new(workspace, options, window, cx));
        close_through(&workbench, window, cx);
        cx.new(|cx| Root::new(workbench, window, cx))
    });
    cx.spawn(async move |_| {
        if let Err(error) = opened.await {
            eprintln!("error: cannot open a window: {error:#}");
            std::process::exit(1);
        }
    })
    .detach();
}

/// Every way to close the window asks about unsaved changes. Without a window the program ends.
fn close_through(workbench: &Entity<Workbench>, window: &mut Window, cx: &mut App) {
    let closing = workbench.downgrade();
    window.on_window_should_close(cx, move |window, cx| {
        // The workbench removes the window itself once nothing is lost.
        closing.update(cx, |workbench, cx| workbench.close(window, cx)).is_err()
    });

    let handle = window.window_handle();
    let workbench = workbench.downgrade();
    let close = move |cx: &mut App| {
        let workbench = workbench.clone();
        // The window cannot be updated again while it is still dispatching the action.
        cx.defer(move |cx| {
            let asked = handle.update(cx, |_, window, cx| {
                workbench.update(cx, |workbench, cx| workbench.close(window, cx))
            });
            if !matches!(asked, Ok(Ok(()))) {
                cx.quit();
            }
        });
    };
    let quit = close.clone();
    cx.on_action(move |_: &CloseWindow, cx| close(cx));
    cx.on_action(move |_: &Quit, cx| quit(cx));
}
