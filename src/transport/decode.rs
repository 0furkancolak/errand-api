//! Undoes the compression that the server chose.

use std::io::{self, Read};

use anyhow::{Result, anyhow};
use flate2::read::{DeflateDecoder, MultiGzDecoder, ZlibDecoder};
use ureq::http::{HeaderMap, header};

use super::too_large;
use crate::limited_read::read_up_to;

pub const ACCEPTED_ENCODINGS: &str = "gzip, deflate";

#[derive(Clone, Copy)]
enum Encoding {
    Gzip,
    Deflate,
}

/// The limit applies to the unpacked size too, because a small body can unpack to a huge one.
/// A body with an encoding this program does not know is returned as it came.
pub fn decode(headers: &HeaderMap, mut body: Vec<u8>, limit: u64) -> Result<Vec<u8>> {
    if body.is_empty() {
        return Ok(body);
    }
    let Some(encodings) = known_encodings(headers) else {
        return Ok(body);
    };
    // They are listed in the order they were applied.
    for encoding in encodings.into_iter().rev() {
        let unpacked = unpack(encoding, &body, limit)
            .map_err(|_| anyhow!("the compressed response body is damaged or cut off"))?;
        body = unpacked.ok_or_else(|| too_large(limit))?;
    }
    Ok(body)
}

fn known_encodings(headers: &HeaderMap) -> Option<Vec<Encoding>> {
    let mut encodings = Vec::new();
    for value in headers.get_all(header::CONTENT_ENCODING) {
        for name in value.to_str().ok()?.split(',') {
            match name.trim().to_ascii_lowercase().as_str() {
                "gzip" | "x-gzip" => encodings.push(Encoding::Gzip),
                "deflate" => encodings.push(Encoding::Deflate),
                "identity" | "" => {}
                _ => return None,
            }
        }
    }
    Some(encodings)
}

fn unpack(encoding: Encoding, body: &[u8], limit: u64) -> io::Result<Option<Vec<u8>>> {
    let reader: Box<dyn Read + '_> = match encoding {
        Encoding::Gzip => Box::new(MultiGzDecoder::new(body)),
        Encoding::Deflate if has_zlib_header(body) => Box::new(ZlibDecoder::new(body)),
        Encoding::Deflate => Box::new(DeflateDecoder::new(body)),
    };
    read_up_to(reader, limit)
}

/// The standard asks for a zlib wrapper, but some servers send bare deflate data.
fn has_zlib_header(body: &[u8]) -> bool {
    const DEFLATE_METHOD: u8 = 8;
    match body {
        [first, second, ..] => {
            first & 0x0f == DEFLATE_METHOD && u16::from_be_bytes([*first, *second]) % 31 == 0
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests;
