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
mod update_bar;
mod view;
mod workbench;

use anyhow::Result;
use gpui::{
    App, AppContext, Entity, TitlebarOptions, Window, WindowBounds, WindowOptions, actions, point, px, size,
};
use gpui_component::{Root, Theme};

use self::workbench::Workbench;
use crate::cli::SendOptions;
use crate::workspace::Workspace;

const APP_NAME: &str = "errand-api";

actions!(
    errand_api,
    [
        Send,
        CancelSending,
        RunAll,
        Save,
        NewRequest,
        DuplicateRequest,
        DeleteRequest,
        MoveUp,
        MoveDown,
        ImportCurl,
        ImportFile,
        ReadFolderAgain,
        FocusCommand,
        LeaveCommand,
        FirstMatch,
        PreviousMatch,
        NextMatch,
        PreviousRequest,
        NextRequest,
        PreviousFolder,
        NextFolder,
        NextEnvironment,
        ShowVariables,
        SearchResponse,
        ToggleSidePanel,
        ToggleTheme,
        CloseWindow,
        Quit,
    ]
);

pub fn run(workspace: Workspace, options: SendOptions) -> Result<()> {
    screen::check()?;
    #[cfg(windows)]
    crate::own_console::close();
    screen::application().with_assets(theme::Icons).run(move |cx: &mut App| {
        gpui_component::init(cx);
        if let Err(error) = theme::install(cx) {
            eprintln!("warning: using the standard colors: {error:#}");
        }
        cx.bind_keys(keys::bindings());
        keys::set_menus(cx);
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
}

fn window_options(cx: &App) -> WindowOptions {
    WindowOptions {
        // On macOS the toolbar takes the place of the title bar.
        titlebar: Some(TitlebarOptions {
            title: Some(APP_NAME.into()),
            appears_transparent: cfg!(target_os = "macos"),
            traffic_light_position: Some(point(px(13.), px(13.))),
        }),
        window_min_size: Some(size(px(480.), px(400.))),
        window_bounds: Some(WindowBounds::centered(None, size(px(1200.), px(760.)), cx)),
        app_id: Some(APP_NAME.to_owned()),
        ..Default::default()
    }
}

fn open_window(workspace: Workspace, options: SendOptions, cx: &mut App) {
    let connected = screen::connect(cx);
    cx.spawn(async move |cx| {
        let opened = async {
            connected.await?;
            let window_options = cx.update(|cx| window_options(cx));
            let build = move |window: &mut Window, cx: &mut App| {
                Theme::sync_system_appearance(Some(window), cx);
                let workbench = cx.new(|cx| Workbench::new(workspace, options, window, cx));
                close_through(&workbench, window, cx);
                cx.new(|cx| Root::new(workbench, window, cx))
            };
            cx.open_window(window_options, build).await
        };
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
