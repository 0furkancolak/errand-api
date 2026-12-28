# Changelog

## 0.3.0

- The window tells when a new version is out, and installs it when you click. The daily look can be turned off in the menu

## 0.2.0

- The licence is Apache-2.0 instead of MIT
- A disk image (`.dmg`) for Mac, setup program for Windows and a `.deb` package for Debian and Ubuntu
- The macOS package also runs on Macs with an Intel processor.
- A package for Windows (x86_64), with the window.
- Installation with Homebrew and Scoop.

## 0.1.0

The first version.

- Save, edit, copy, rename, list, send and delete requests that are kept in text files and folders.
- Variables from environment files, with escapes for addresses and JSON, and a list of the missing ones.
- `run` sends a folder in order. Values captured from a response can be used by the next request, and expectations decide the
  exit code.
- Bearer, Basic and API key login, GraphQL bodies, multipart uploads, session cookies and redirects.
- gzip, deflate, brotli and zstd responses, with limits for time and size.
- A history of masked responses, and a comparison of two of them.
- Import of curl commands, OpenAPI 3 and Postman 2 files. Export as curl, JavaScript, Python and Rust.
- An optional window with the saved requests, the chosen request and its response.
