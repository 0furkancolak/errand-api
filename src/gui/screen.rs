//! The connection to the screen. Linux tells through the environment whether there is one. Without
//! it the window would wait forever in the background.

use std::ffi::OsString;

use anyhow::{Result, ensure};

const VARIABLES: [&str; 2] = ["WAYLAND_DISPLAY", "DISPLAY"];

pub fn check() -> Result<()> {
    ensure!(
        !cfg!(target_os = "linux") || is_named(|variable| std::env::var_os(variable)),
        "there is no screen for the window (neither DISPLAY nor WAYLAND_DISPLAY is set)"
    );
    Ok(())
}

fn is_named(read: impl Fn(&str) -> Option<OsString>) -> bool {
    VARIABLES.into_iter().filter_map(read).any(|value| !value.is_empty())
}

#[cfg(target_os = "linux")]
pub use linux::*;
#[cfg(not(target_os = "linux"))]
pub use other::*;

#[cfg(target_os = "linux")]
mod linux {
    use gpui::{App, Application, GraphicalEnvironment, Result, Task, WindowingRequest};

    /// Not connected yet: the application would panic if the display server cannot be reached.
    pub fn application() -> Application {
        gpui_platform::application().with_windowing(WindowingRequest::Headless)
    }

    pub fn connect(cx: &App) -> Task<Result<()>> {
        let mut environment = GraphicalEnvironment::detect();
        environment.activation_token = std::env::var("XDG_ACTIVATION_TOKEN").ok();
        cx.request_windowing(WindowingRequest::Windowed(environment))
    }
}

#[cfg(not(target_os = "linux"))]
mod other {
    use gpui::{App, Application, Result, Task};

    pub fn application() -> Application {
        gpui_platform::application()
    }

    pub fn connect(_: &App) -> Task<Result<()>> {
        Task::ready(Ok(()))
    }
}

#[cfg(test)]
mod tests;
