use std::io::{self, Read};

use anyhow::{Context, Result, bail};

/// Reads everything, or returns `None` when there is more than `limit` bytes.
pub fn read_up_to(reader: impl Read, limit: u64) -> io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    // One extra byte tells "exactly at the limit" apart from "over the limit".
    reader.take(limit + 1).read_to_end(&mut bytes)?;
    let fits = bytes.len() as u64 <= limit;
    Ok(fits.then_some(bytes))
}

pub fn read_text(reader: impl Read, limit: u64) -> Result<String> {
    let Some(bytes) = read_up_to(reader, limit)? else {
        bail!("larger than {limit} bytes");
    };
    String::from_utf8(bytes).ok().context("not valid UTF-8 text")
}
