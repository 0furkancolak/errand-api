//! Starting the program the way a double click on `errand-api.app` does.

use std::path::Path;
use std::process::Command;

use crate::workspace::{Outcome, Workspace};

/// Finder passes no arguments, starts in `/`, and knows only the folders of the system.
fn open_from(folder: &str, workspace: &Workspace) -> Outcome {
    // A hard link needs the file system of the program, which the temporary folder may not be on.
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(folder);
    std::fs::create_dir_all(&folder).unwrap();
    let program = folder.join("errand-api");
    let _ = std::fs::remove_file(&program);
    // A copy cannot be started while a process of another test still holds it open for writing.
    std::fs::hard_link(env!("CARGO_BIN_EXE_errand-api"), &program).unwrap();
    let mut command = Command::new(program);
    command.env_clear().env("HOME", &workspace.dir).env("PATH", "/usr/bin:/bin").current_dir("/");
    command.output().unwrap().into()
}

/// macOS always has a screen, so there the window would really open and the test would not end.
#[cfg(any(target_os = "linux", not(feature = "gui")))]
#[test]
fn opens_the_window_inside_a_bundle() {
    let opened = open_from("errand-api.app/Contents/MacOS", &Workspace::new());
    assert!(!opened.success && !opened.stderr.contains("Usage"), "{}", opened.stderr);
    // Without a screen this is as far as the window comes.
    let reason = if cfg!(feature = "gui") { "no screen" } else { "this build has no window" };
    assert!(opened.stderr.contains(reason), "{}", opened.stderr);
}

#[test]
fn shows_the_usage_outside_a_bundle() {
    let shown = open_from("bin", &Workspace::new());
    assert!(!shown.success && shown.stderr.contains("Usage: errand-api"), "{}", shown.stderr);
}
