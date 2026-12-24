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
- Test against a local mock server.

## Window

- `errand-api gui` opens a GPUI window. It is behind the `gui` Cargo feature, which is off by default. A build without it says how to install it.
- Request list, request editor (method, address, headers, body, form), choice of environment file, send and cancel.
- Response status, duration, headers and pretty JSON, with search and copy.
- Sensitive headers are masked here too. The window and the command line share their logic.
- Sending and formatting never block the window. Closing it or pressing Cmd+Q ends the program.
- Looks like a modern desktop app: toolbar, sidebar with method badges, cards, status badges, icons, highlighted JSON, and
  designed empty, loading and error states.
- Address parameters can be edited as rows. The request list can be searched.
- Light and dark theme, keyboard use, usable in a small window. The state logic is tested without a window.

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
