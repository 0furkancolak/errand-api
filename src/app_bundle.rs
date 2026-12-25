//! A double click on `errand-api.app` starts the program without arguments, a terminal or a useful
//! current folder.

use std::ffi::OsStr;
use std::path::Path;

const PROGRAM_FOLDER: &str = "Contents/MacOS";
const EXTENSION: &str = "app";

pub fn contains(program: &Path) -> bool {
    let bundle = program.ancestors().nth(3);
    program.parent().is_some_and(|folder| folder.ends_with(PROGRAM_FOLDER))
        && bundle.and_then(Path::extension) == Some(OsStr::new(EXTENSION))
}

#[cfg(test)]
mod tests;
