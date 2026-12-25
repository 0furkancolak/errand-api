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
    assert_eq!(decoded("compress", b"raw".to_vec()).unwrap(), b"raw");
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

const HELLO: &[u8] = b"hello hello hello";
const HELLO_BROTLI: [u8; 20] = [
    0x1b, 0x10, 0x00, 0xf8, 0x8d, 0x94, 0x6e, 0xde, 0x44, 0x55, 0x86, 0x96, 0x6c, 0x20, 0x6f, 0x01, 0x4f,
    0x1c, 0x60, 0x1c,
];
const HELLO_ZSTD: [u8; 21] = [
    0x28, 0xb5, 0x2f, 0xfd, 0x20, 0x11, 0x65, 0x00, 0x00, 0x30, 0x68, 0x65, 0x6c, 0x6c, 0x6f, 0x20, 0x01,
    0x00, 0x31, 0x4a, 0x11,
];
/// 5000 zero bytes.
const BOMB_ZSTD: [u8; 19] = [
    0x28, 0xb5, 0x2f, 0xfd, 0x60, 0x88, 0x12, 0x4d, 0x00, 0x00, 0x10, 0x00, 0x00, 0x01, 0x00, 0x83, 0xd3,
    0x03, 0x2c,
];

#[test]
fn unpacks_brotli_and_zstd() {
    assert_eq!(decoded("br", HELLO_BROTLI.to_vec()).unwrap(), HELLO);
    assert_eq!(decoded("zstd", HELLO_ZSTD.to_vec()).unwrap(), HELLO);
    assert_eq!(decoded("zstd", HELLO_ZSTD.repeat(2)).unwrap(), HELLO.repeat(2));
}

#[test]
fn watches_brotli_and_zstd_too() {
    let message = decoded("zstd", BOMB_ZSTD.to_vec()).unwrap_err().to_string();
    assert!(message.contains("larger than 1000 bytes"), "{message}");
    for (encoding, body) in
        [("br", &HELLO_BROTLI[..9]), ("zstd", &HELLO_ZSTD[..15]), ("br", b"no"), ("zstd", b"no")]
    {
        let message = decoded(encoding, body.to_vec()).unwrap_err().to_string();
        assert!(message.contains("damaged"), "{encoding}: {message}");
    }
}
