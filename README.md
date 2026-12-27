<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="Logo of Errand API">

<h1>Errand API</h1>

Keeps HTTP requests in plain text files, sends them in order and checks the responses, on the command line or in a window.

[Website](https://errand-api.nafru.com/en/) | [Download](https://github.com/0furkancolak/errand-api/releases/latest) | [Sponsor](https://github.com/sponsors/nafrucom)

English | [Türkçe](README.tr.md) | [Deutsch](README.de.md)

[![Latest release](https://img.shields.io/github/v/release/0furkancolak/errand-api?label=release)](https://github.com/0furkancolak/errand-api/releases/latest)
[![State of the CI](https://github.com/0furkancolak/errand-api/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/errand-api/actions/workflows/ci.yml)
[![Licence: Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-blue)](LICENSE)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/ekran-koyu.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/ekran.png">
  <img src="docs/ekran.png" alt="The window of Errand API: saved requests in folders on the left, the request list-orders on the right, and below it the response 200 OK with three passed checks and the JSON as a tree">
</picture>

## Your API requests are locked in an app

You collect requests in a graphical client. Then it asks for an account, the collection lives apart from the code, and nobody updates it when the API changes. curl is fine for one request, but carrying the token from the sign-in to the next call is manual work.

Errand API stores each request as a readable TOML file. The files can live in your repository and show up in code review. A whole folder runs from top to bottom, carries values from one response to the next request and checks what comes back, in CI as well. There is no account, and requests go only to the addresses you enter.

## Features

- **Variables.** Names such as `{{base_url}}` are filled from an environment file when the request is sent. A missing one is named in the error.
- **Chains.** `--capture 'token = json $.token'` hands a value from one response to the next request.
- **Checks.** `status 200`, `time < 500` or `json $.total == 3`. If one fails, the exit code is not 0.
- **Import and export.** Reads curl commands, OpenAPI 3 and Postman 2 files. Writes curl, JavaScript (fetch), Python and Rust.
- **What APIs need.** Bearer, Basic and API key login, GraphQL, file uploads, cookies, redirects, and compressed responses.
- **History.** Keeps recent responses, masks the secrets it knows, and compares two of them.
- **Limits you set.** A timeout and a largest response size, 30 seconds and 10 MiB by default.
- **A window.** The same files with a JSON tree, the time of each phase and a light and dark theme.

## Install

All packages include the window and the `errand-api` command.

### macOS

With [Homebrew](https://brew.sh). The Mac package runs on Apple Silicon and Intel.

```sh
brew install --cask 0furkancolak/tap/errand-api
```

### Windows

With [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install errand-api
```

### Installers

[The page of the latest release](https://github.com/0furkancolak/errand-api/releases/latest) has `.dmg` for Mac, `-setup.exe` for Windows and `.deb` for Debian and Ubuntu, and a `.tar.gz` for other Linux systems. The Mac package is signed and approved by Apple. The Windows file is not signed, so Windows warns when it is opened.

### From source

With a current stable Rust (tried with 1.101) and a C compiler:

```sh
git clone https://github.com/0furkancolak/errand-api
cd errand-api
cargo install --locked --path .                  # command line only
cargo install --locked --features gui --path .   # with the window
```

The packages that Linux needs for the window are in [the reference](docs/usage.md#packages).

## Quick start

Variables go into `~/.config/errand-api/default.env`, on Windows into `%APPDATA%\errand-api\default.env`:

```
base_url=http://127.0.0.1:8000
password=demo-password
```

Then save two requests and run them in order:

```sh
errand-api save orders/sign-in '{{base_url}}/login' -d '{"password": "{{password|json}}"}' \
    --order 1 --capture 'token = json $.token' --expect 'status 200'
errand-api save orders/list '{{base_url}}/orders' --auth 'bearer {{token}}' \
    --order 2 --expect 'json $.total == 3'
errand-api run orders                       # sends the folder and checks the responses
errand-api history orders/list              # the kept responses
errand-api export orders/list --as python   # the request as Python code
errand-api gui                              # the same requests in a window
```

The quotes are those of the shells of macOS and Linux. In `cmd.exe` and Windows PowerShell 5, `--body-file` reads the body from a file instead. In the window, `Cmd+L` goes to the field at the top, `Cmd+Enter` sends and `Cmd+S` saves (`Ctrl` on Linux and Windows). `errand-api help` lists every command.

## Limits

- **Nothing on the disk is encrypted.** Environment files, request files and named sessions are readable by whoever can read your files. A secret typed directly after `-H` or `-d` also lands in the history of your shell. Use a variable instead.
- **Masking only covers secrets that the program can recognise.** The body of a response is shown as it is. `--no-history` keeps nothing, and `errand-api history --clear` deletes the history.
- On Windows the files get the access rights of their folder, so a folder outside your profile may be open to others.
- No HTTP/2, WebSocket, OAuth flow or scripts. Swagger 2 files are not imported.
- Tried on macOS 27.3 on an Apple M4. The clipboard, mouse clicks, a certificate trusted in the Keychain, a real Intel Mac and older versions of macOS were not tried.
- **Nobody has used it on Windows by hand yet.** HTTPS, the file dialog and the clipboard were not tried there.
- The present look of the window has not been tried on Linux, and Wayland was never tried. Nothing was tried with a proxy.

[All limits](docs/usage.md#limits)

## Documentation

- [Detailed reference](docs/usage.md): every command and option, the file format, masking and all limits
- [Changelog](CHANGELOG.md)

## Contributing

Bugs and ideas are welcome in [the issues](https://github.com/0furkancolak/errand-api/issues). `cargo test` runs the tests. A security problem does not belong in a public issue. [SECURITY.md](SECURITY.md) says how to report it privately.

## Support

If Errand API is useful to you, you can support it on [GitHub Sponsors](https://github.com/sponsors/nafrucom). Every feature stays free either way. For anything else there is [the contact page of Nafru](https://nafru.com/en/contact).

## Licence

[Apache-2.0](LICENSE). The licences of the software inside are in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).
