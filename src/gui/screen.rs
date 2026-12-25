//! Linux tells through the environment whether there is a screen. Without one the window would
//! wait forever in the background.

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

#[cfg(test)]
mod tests;
