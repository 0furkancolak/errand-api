use std::io::{self, Write};

use anyhow::{Result, ensure};

use super::print_notes;
use crate::cli::ImportFileArgs;
use crate::importer::{ImportedFile, import_into};
use crate::store::IfExists;
use crate::workspace::Workspace;

pub fn import_file(workspace: &Workspace, args: ImportFileArgs) -> Result<()> {
    let folder = args.into.as_deref().map(|folder| folder.trim_end_matches('/'));
    ensure!(folder != Some(""), "the folder needs a name");
    let ImportedFile { folder, count, notes } =
        import_into(workspace, &args.file, folder, IfExists::from_force(args.force))?;
    print_notes(&notes);
    writeln!(io::stdout(), "Saved {count} request(s) in {folder}/")?;
    Ok(())
}
