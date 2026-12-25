# errand-api

HTTP isteği kaydeder ve gönderir (küçük Postman).

## Requirements

- Save a named request (method, URL, headers, body) to a readable file; list, send and delete saved requests.
- Variables such as `{{base_url}}` come from an environment file. An unknown variable is an error that names it.
- Print status, duration, headers and pretty JSON. Mask sensitive headers such as `Authorization` and `Cookie`.
- Timeouts and a response size limit, both configurable.
- Change a saved request with `edit`.
- Follow redirects only when asked (`--follow`), up to a fixed number. Secret headers are not sent to another origin.
- Unpack gzip and deflate responses. The size limit also covers the unpacked body.
- Upload files as a multipart form.
- Export a request as a curl command, with secrets left as variable names, and import a curl command.
- Requests can live in folders, be copied and renamed. Files and commands of earlier versions keep working.
- Capture values from a response (JSON path or header) as variables, and check expectations about status, time, headers and
  JSON. `run <folder>` sends a folder in order and reports with its exit code.
- Keep the last responses of a request, limited in number and size, with secrets masked, and compare two of them. This can be
  switched off.
- Bearer, Basic and API key login whose secret comes from a variable. Optional session cookies. GraphQL bodies.
- Show where the time went: connection, first byte, download.
- Escape a variable for an address or for JSON on request. Tell which variables an environment file lacks.
- Unpack brotli and zstd too. Export as JavaScript, Python and Rust code, with secrets as variable names.
- Import OpenAPI and Postman files from the disk.
- Test against a local mock server.

## Window

- `errand-api gui` opens a GPUI window. It is behind the `gui` Cargo feature, which is off by default. A build without it says how to install it.
- A notebook, not a copy of Postman: every request is a cell with its answer right below. Cells run in order and hand values on.
- One large line on top sends a typed request or a curl command and finds saved requests.
- Variables are colored capsules with their value as a hint, masked when secret. Missing ones stand out.
- Response status, duration, headers and a JSON tree that folds and can be searched by words or path, with copy and history.
- Sensitive headers are masked here too. The window and the command line share their logic.
- Sending and formatting never block the window. Closing it or pressing Cmd+Q ends the program.
- Its own look: warm paper, violet and peach, chapters as tabs whose open one is filled, never a line that
  bends around rounded corners, with designed empty, loading and error states.
- Light and dark theme, keyboard use, usable in a small window. The state logic is tested without a window.

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
