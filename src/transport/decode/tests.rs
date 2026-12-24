use std::io::Write;

use flate2::Compression;
use flate2::write::{DeflateEncoder, GzEncoder, ZlibEncoder};
use ureq::http::HeaderValue;

use super::*;

const LIMIT: u64 = 1000;

fn gzip(data: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

fn decoded(encoding: &'static str, body: Vec<u8>) -> Result<Vec<u8>> {
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_ENCODING, HeaderValue::from_static(encoding));
    decode(&headers, body, LIMIT)
}

#[test]
fn unpacks_gzip_and_both_kinds_of_deflate() {
    let mut zlib = ZlibEncoder::new(Vec::new(), Compression::default());
    zlib.write_all(b"hello").unwrap();
    let mut bare = DeflateEncoder::new(Vec::new(), Compression::default());
    bare.write_all(b"hello").unwrap();

    assert_eq!(decoded("GZIP", gzip(b"hello")).unwrap(), b"hello");
    assert_eq!(decoded("deflate", zlib.finish().unwrap()).unwrap(), b"hello");
    assert_eq!(decoded("deflate", bare.finish().unwrap()).unwrap(), b"hello");
    assert_eq!(decoded("gzip, gzip", gzip(&gzip(b"hello"))).unwrap(), b"hello");
}

#[test]
fn leaves_unknown_encodings_and_empty_bodies_alone() {
    assert_eq!(decoded("br", b"raw".to_vec()).unwrap(), b"raw");
    assert_eq!(decoded("gzip", Vec::new()).unwrap(), b"");
}

#[test]
fn limits_the_unpacked_size() {
    let limit = usize::try_from(LIMIT).unwrap();
    assert_eq!(decoded("gzip", gzip(&vec![b'x'; limit])).unwrap().len(), limit);
    let message = decoded("gzip", gzip(&vec![b'x'; limit + 1])).unwrap_err().to_string();
    assert!(message.contains("larger than 1000 bytes"), "{message}");
}

#[test]
fn reports_damaged_data() {
    let mut cut = gzip(b"hello");
    cut.truncate(12);
    for body in [cut, b"not gzip".to_vec()] {
        assert!(decoded("gzip", body).unwrap_err().to_string().contains("damaged"));
    }
}
