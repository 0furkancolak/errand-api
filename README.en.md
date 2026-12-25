<img src="assets/logo/logo.svg" width="96" alt="errand-api logo">

# errand-api

[Türkçe](README.md) (the full documentation)

A small tool that keeps HTTP requests in plain text files, runs them in order and checks the responses. Use it from the
command line, or in an optional window.

![Saved requests on the left, the chosen request with its response on the right](docs/ekran.png)

## What it does

- Saves requests as readable TOML files, in folders if you like (`orders/create`).
- Fills `{{variables}}` from an environment file. A missing one is an error that names it.
- Hands values from one response to the next request, checks expectations, and runs a whole folder.
- Knows Bearer, Basic and API key login, GraphQL, multipart uploads, session cookies and redirects.
- Unpacks gzip, deflate, brotli and zstd, and shows where the time went.
- Masks secrets on the screen, and keeps the last responses without the secrets it knows.
- Imports curl commands, OpenAPI 3 and Postman 2 files. Exports curl, JavaScript, Python and Rust.

## Install

From a release, once there is one: on macOS move `errand-api.app` to Applications and open it. If the package is not
notarized, macOS blocks the first start until you choose "Open Anyway" in System Settings > Privacy & Security. On Linux
copy `errand-api` to `~/.local/bin`, and the contents of `share` to `~/.local/share`.

From source, with a current stable Rust and a C compiler:

```sh
cargo install --locked --path .                  # command line only
cargo install --locked --features gui --path .   # with the window
```

To build the window on Linux you also need `libxkbcommon-x11-dev`, `libwayland-dev` and `libfontconfig1-dev`, and to run it a
Vulkan driver.

## Examples

Put your variables into `~/.config/errand-api/default.env`:

```
base_url=http://127.0.0.1:8000
password=demo-password
```

```console
$ errand-api save orders/sign-in '{{base_url}}/login' -d '{"password": "{{password|json}}"}' \
    --order 1 --capture 'token = json $.token' --expect 'status 200'
$ errand-api save orders/list '{{base_url}}/orders' --auth 'bearer {{token}}' \
    --order 2 --expect 'json $.total == 3'
$ errand-api run orders
$ errand-api send orders/sign-in
$ errand-api history orders/list
$ errand-api export orders/list --as python
$ errand-api gui
```

`errand-api help` and `errand-api help COMMAND` describe everything else. The exit code is not 0 when a request cannot be sent
or an expectation is not met.

## Limits

- Tried on macOS 27.3, Apple M4: the command line against local servers, and the window with its menus and shortcuts in
  light and dark. Not tried there: a certificate that is trusted in the Keychain, the clipboard, mouse clicks, choosing a
  file in the file dialog, Intel processors and older versions of macOS.
- The new look of the window was not tried on Linux yet. The one before it was tried on X11, not on Wayland.
- No HTTP/2, WebSocket, OAuth flow or scripts. Swagger 2 files are not imported.
- Request files, environment files and named sessions are not encrypted. The history hides only secrets that the program can
  recognize; `--no-history` turns it off and `errand-api history --clear` deletes it.

## License

[MIT](LICENSE). The licenses of the included open source software are in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).
