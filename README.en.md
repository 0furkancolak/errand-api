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

**macOS**, with [Homebrew](https://brew.sh). The package runs on Apple Silicon and Intel:

```sh
brew install --cask 0furkancolak/tap/errand-api
```

The package for **Linux** is on the Releases page.

**Windows**, with [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install errand-api
```

Installers are on [the page of the latest release](https://github.com/0furkancolak/errand-api/releases/latest): `.dmg` for Mac, `-setup.exe` for Windows, `.deb` for Debian and Ubuntu. The Windows file is not signed, so Windows warns when it is opened.

The packages can also be downloaded by hand from the [Releases](https://github.com/0furkancolak/errand-api/releases) page.
All of them contain the window.

- **macOS (Apple Silicon and Intel):** move `errand-api.app` to Applications and open it. The package is signed and approved
  by Apple.
- **Linux (x86_64):** copy `errand-api` to `~/.local/bin`, and the contents of `share` to `~/.local/share`.
- **Windows (x86_64):** copy `errand-api.exe` to a folder on your `PATH`. A double click opens the window. The package is not
  signed, so Windows warns when a copy downloaded by hand is opened.

From source, with a current stable Rust and a C compiler:

```sh
cargo install --locked --path .                  # command line only
cargo install --locked --features gui --path .   # with the window
```

To build the window on Linux you also need `libxkbcommon-x11-dev`, `libwayland-dev` and `libfontconfig1-dev`, and to run it a
Vulkan driver.

## Examples

Put your variables into `~/.config/errand-api/default.env`, on Windows `%APPDATA%\errand-api\default.env`:

```
base_url=http://127.0.0.1:8000
password=demo-password
```

The quotes are those of the shells of macOS and Linux. `cmd.exe` does not know single quotes, and Windows PowerShell 5 drops
the double quotes inside them; there `--body-file` reads a body from a file.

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

- On Windows the tests run on a Windows Server 2022 machine of GitHub. The window was opened there without a graphics card
  and a picture of it was checked, but nobody has used it by hand. HTTPS, the certificate store of Windows, the file dialog
  and the clipboard were not tried there.
- On Windows the files get the access rules of their folder. Your profile is closed to other users, but another folder, chosen
  with `--dir` or `ERRAND_API_DIR`, may not be. Names of devices such as `con` and `nul`, and names that end with a dot, cannot
  be used for requests. A cancelled request stops at once in the window, but if the server ignores that, waiting for it goes on
  in the background until `--timeout`. An exported curl command is meant for the shells of macOS and Linux.
- Tried on macOS 27.3, Apple M4: the command line against local servers, and the window with its menus and shortcuts in
  light and dark. Not tried there: a certificate that is trusted in the Keychain, the clipboard, mouse clicks, choosing a
  file in the file dialog, and older versions of macOS. The Intel version is tried with Rosetta, not on a real Intel Mac.
- The new look of the window was not tried on Linux yet. The one before it was tried on X11, not on Wayland.
- No HTTP/2, WebSocket, OAuth flow or scripts. Swagger 2 files are not imported.
- Request files, environment files and named sessions are not encrypted. The history hides only secrets that the program can
  recognize; `--no-history` turns it off and `errand-api history --clear` deletes it.

## License

[Apache-2.0](LICENSE). The licenses of the included open source software are in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).
