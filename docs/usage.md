# Errand API: detailed reference

[Türkçe](usage.tr.md) | [Main page](../README.md)

This page has every option, the file formats, how the program works and the full list of limits. The short introduction and the installation are on [the main page](../README.md).

## Packages

The [Releases](https://github.com/0furkancolak/errand-api/releases) page has a `.dmg` for macOS, a `-setup.exe` for Windows, and a `.deb` and a `.tar.gz` for Linux. All of them include the window.

- macOS (Apple Silicon and Intel): open the `.dmg` and drag `Errand API.app` to the Applications folder. A double click opens the window. The package is signed and approved by Apple. `brew install --cask 0furkancolak/tap/errand-api` installs the same app and also puts the command `errand-api` on your `PATH`.
- Linux: install the `.deb`, or unpack the `.tar.gz` and copy the `errand-api` program to `~/.local/bin` and the content of the `share` folder to `~/.local/share`. The program then appears in the menu.
- Windows (x86_64): install with the `-setup.exe` or with Scoop. `errand-api gui` opens the window. The package is not signed, so Windows warns when a copy downloaded by hand is opened.

**From source.** You need a current stable Rust (tried with 1.101, an older one may not be enough for the window) and a C compiler (the Xcode command line tools on macOS). In the folder of the repository:

```sh
cargo install --locked --path .                  # command line only
cargo install --locked --features gui --path .   # with the window
```

Building the window on Linux needs `libxkbcommon-x11-dev`, `libwayland-dev` and `libfontconfig1-dev`, and running it needs a Vulkan driver (`mesa-vulkan-drivers`). `packaging/package.sh` makes the package.

## Running it

First create `~/.config/errand-api/default.env` (on Windows `%APPDATA%\errand-api\default.env`), the file for your variables:

```
# A comment
base_url=http://127.0.0.1:8000
token=demo-token
```

The address must start with `http://` or `https://`. In a value without quotes, a `#` after a space starts a comment. Such a value can be written in quotes: `password="a #1"`. An `export` at the start of a line is ignored.

After that, requests can be saved and sent. The examples are written for the shells of macOS and Linux. `cmd.exe` does not know single quotes, and Windows PowerShell 5 does not pass on the double quotes inside them. There, `--body-file` can read a body from a file.

```console
$ errand-api save create-user '{{base_url}}/users' \
    -H 'Content-Type: application/json' \
    -H 'Authorization: Bearer {{token}}' \
    -d '{"name": "Ada"}'
Saved create-user to /Users/ada/.config/errand-api/requests/create-user.toml

$ errand-api list
create-user  POST     {{base_url}}/users

$ errand-api send create-user
> POST {{base_url}}/users
> Content-Type: application/json
> Authorization: ***

< 201 Created (4 ms, 44 bytes)
< time: connect 0 ms, first byte 3 ms, download 0 ms
< content-type: application/json
< set-cookie: ***
< content-length: 44

{
  "id": 7,
  "name": "Ada",
  "tags": [
    "a",
    "b"
  ]
}

$ errand-api delete create-user
Deleted create-user
```

A saved request can be changed, can upload a file, and can be turned into curl and back:

```console
$ errand-api edit create-user -H 'Accept: application/json' --remove-header Authorization
$ errand-api save upload '{{base_url}}/files' -F title=Report -F 'file=@report.pdf;type=application/pdf'
$ errand-api export create-user
$ errand-api import orders "curl -H 'Accept: application/json' https://api.example.com/orders"
```

Without a text, `import` reads standard input, so a command on the clipboard can be saved with `pbpaste | errand-api import orders`.

A `Content-Type` header is not added by itself for a JSON body. It has to be given with `-H`, as in the example.

### Running a folder, carrying values and expectations

```console
$ errand-api save orders/sign-in '{{base_url}}/login' -d '{"password": "{{password|json}}"}' \
    --order 1 --capture 'token = json $.token' --expect 'status 200'
$ errand-api save orders/list '{{base_url}}/orders' --auth 'bearer {{token}}' \
    --order 2 --expect 'json $.total == 3' --expect 'time < 500'
$ errand-api run orders
ok    orders/sign-in  200 OK (4 ms, 85 bytes)
      ok   status 200
      = captured {{token}}
FAIL  orders/list     200 OK (5 ms, 313 bytes)
      FAIL json $.total == 3: got 4
      ok   time < 500

1 passed, 1 failed
error: 1 request(s) failed
```

`run` sends the requests of a folder by their `order` value and then by name. If one of them fails, the exit code is not 0. Without an expectation about the status, a status of 400 or more counts as a failure too. `--stop-on-failure` stops at the first failure.

| Rule | Examples |
| --- | --- |
| `--capture 'name = source'` | `id = json $.items[0].id`, `next = header Location`, `status`, `time`, `body` |
| `--expect 'source condition'` | `status 2xx`, `time < 500`, `header X-Id exists`, `json $.name == "Ada"`, `body contains ok` |
| Conditions | `==`, `!=`, `<`, `<=`, `>`, `>=`, `contains`, `exists`, `missing` |
| `--auth` | `bearer {{token}}`, `basic ada:{{password}}`, `header X-Key: {{key}}`, `query key={{key}}` |

The secret of a login has to come from a variable. If it is written out, the request is not saved.

| Command | What it does |
| --- | --- |
| `list [folder]`, `copy A B`, `rename A B` | Lists, copies, renames (and moves the history along) |
| `run [folder or request]` | Sends in order and checks. Without a name it runs everything |
| `history name`, `history name --show 2`, `history --clear` | Lists, shows, deletes the kept responses |
| `diff A`, `diff A@3 A@1`, `diff A B` | Compares the last two responses or two chosen ones. 1 is the newest |
| `vars [target]`, `envs [target]` | Says which variables are missing, and what each environment file lacks. Values are not shown |
| `export name --as fetch` | Writes `curl`, `fetch`, `python` or `rust` code |
| `import-file file.json [--into folder]` | Saves an OpenAPI (JSON, YAML) or Postman collection into a folder |
| `forget name` | Deletes the values and cookies kept with `--session name` |

| Option | Command | Meaning |
| --- | --- | --- |
| `-X`, `--method` | `save`, `edit` | GET, HEAD, POST, PUT, PATCH, DELETE, OPTIONS. `save` uses GET, or POST when there is a body or a form |
| `-H`, `--header` | `save`, `edit` | Header as `Name: value`, can be repeated. `edit` replaces a header of the same name |
| `-d`, `--body` | `save`, `edit` | Text of the body. Unlike curl, `@file` does not read a file, `--body-file` does |
| `--body-file` | `save`, `edit` | Reads the body from a file, or from standard input with `-` |
| `-F`, `--form` | `save`, `edit` | Form field as `name=text` or `name=@file`, can be repeated. Not together with a body |
| `--graphql`, `--graphql-variables` | `save`, `edit` | GraphQL query and its variables, sent as a JSON body |
| `--auth`, `--capture`, `--expect`, `--order` | `save`, `edit` | The rules above. For `edit`, `--no-auth`, `--no-capture` and `--no-expect` remove them |
| `--select` | `send` | Prints only the value at a path of the response such as `$.items[0].id` |
| `--cookies` | `send`, `run`, `gui` | Keeps the cookies of the server until the command ends and sends them back |
| `--session` | `send`, `run`, `gui` | Carries captured values and cookies to later commands in a file with this name |
| `--no-history` | `send`, `run`, `gui` | Does not keep the response. `ERRAND_API_NO_HISTORY=1` turns the history off for good |
| `--url`, `--rename`, `--remove-header`, `--no-body` | `edit` | Changes the address or name, removes a header or the body |
| `--force` | `save`, `import`, `import-file` | Replaces a saved request of the same name |
| `-e`, `--env` | `send`, `run`, `gui` | Environment file, or just `staging` for `staging.env` in the request folder. Without it, `default.env` is used |
| `-L`, `--follow` | `send`, `run`, `gui` | Follows redirects, at most 10 |
| `--timeout` | `send`, `run`, `gui` | Seconds, from 1 to 3600, 30 by default |
| `--max-size` | `send`, `run`, `gui` | Limit for the body of the response in bytes, at most 1 GiB, 10 MiB by default |
| `--dir` | all | Request folder. Can also be set with the environment variable `ERRAND_API_DIR` |

### The window

`errand-api gui` opens the same request folder in a window. A double click on `Errand API.app` opens the same window with the folder `~/.config/errand-api` (on Windows `errand-api.exe` and `%APPDATA%\errand-api`). The saved requests are on the left, the selected request on the right and its response below it.

- **The field at the top:** type `POST {{base_url}}/users {"name": "Ada"}` and press Enter to open and send a new request. A curl command can be pasted. Other words search the saved requests.
- **The list of requests** is divided into folders. Each row has the method, the name, and the status and time of the last response. A click on the name of a folder shows only that folder, and "Run folder" runs it from top to bottom.
- **The Variables tab** has the environment files with the number of variables each one lacks, the variables, and the settings for cookies and redirects. Secrets appear as `***`. A click on a variable lets you set a value for this session only.
- **The response** has the status, time, size, body, headers and kept responses. The time bar shows connection, first byte and download when the mouse is over it.
- **Tree** shows JSON in lines that open and close. You can search it by a word or a path such as `$.items[0]`. The buttons on a line turn the value into a variable for later requests, add it as an expectation or copy its path.
- **History** lists the kept responses and shows the difference between the selected one and the newest.
- If the connection fails, the time runs out or a certificate is refused, the error and its reason appear in place of the response.
- In a narrow window the list is hidden, and the button at the top left opens it.
- You can move between requests without saving them. When the window closes, it asks about requests that are not saved.
- The theme follows the light or dark setting of the system and can be changed in the menu at the top right.

| Shortcut (Ctrl instead of Cmd on Linux and Windows) | What it does |
| --- | --- |
| Cmd+L, Esc | Goes to the field at the top, leaves it |
| Cmd+Enter, Cmd+Shift+Enter | Sends the request, runs all visible requests |
| Cmd+. | Stops sending |
| Cmd+N, Cmd+D, Cmd+S, Cmd+Shift+Backspace | Opens an empty request, duplicates, saves, deletes |
| Alt+Up, Alt+Down | Moves between requests |
| Alt+Page Up, Alt+Page Down | Moves between folders |
| Cmd+E, Cmd+B | Goes to the next environment file, opens and closes the list |
| Cmd+Shift+F | Searches the response |
| Cmd+W, Cmd+Q | Closes the window and quits the program |

## How it works

Each request is a file `requests/<name>.toml` and can be edited by hand:

```toml
method = "POST"
url = "{{base_url}}/users"
headers = [
    "Content-Type: application/json",
    "Authorization: Bearer {{token}}",
]
body = '{"name": "Ada"}'

# Everything below is optional.
auth = "header X-Key: {{key}}"
capture = ["id = json $.id"]
expect = ["status 201", "time < 500"]
order = 2
```

Instead of a body there can be `form = ["name=value"]`, or `query` and `variables` under `[graphql]`. Files of the previous version work as they are.

- Variables work in the address, header values, body, form fields, login and expectations. They are filled in only when the request is sent and are not written to the file.
- A request is shown on the screen with the names of its variables, so their values do not appear in its summary.
- The body of the response goes to standard output and everything else to standard error. This is why `errand-api send x | jq .id` and `errand-api send x > file` work.
- Masking looks at names: headers and address parameters with parts such as `authorization`, `cookie`, `token`, `secret`, `password` or `api-key` are hidden. Where a secret ends cannot be known for sure, so the rest of the address after the first secret parameter is hidden too.
- If a redirect goes to another origin (scheme, host or port), headers that have a secret name or contain a variable are not sent. 307 and 308 ask for the body again. The body is not carried to another origin, and that response is shown as it is.
- `Accept-Encoding: gzip, deflate, br, zstd` is added by itself. `--max-size` applies to the received size and to the unpacked one.
- A captured value goes before a value of the same name in the environment file. `run` and the window keep captured values in memory. With `--session` they are written to `sessions/<name>.json`. The values and cookies in that file are not masked, and only its owner can read it.
- The history is in `history/<name>.json`: at most 20 responses per request and the first 128 KB of each body. Secret headers, and JSON fields with a secret name, become `***` before anything is written. Secrets that the program knows (variables with a secret name or used for a login, from the environment file, the session or that response) are hidden wherever they appear in the headers and body: plain, escaped for JSON, URL or HTML, and inside Base64. If variables are added later, older records stay as they are. `errand-api history --clear` deletes everything.
- A cookie goes back only to the host that set it, and `Path`, `Secure` and its lifetime are respected.
- The content of a form file is not saved. Its full path is saved, and the file is read when the request is sent. A request can send a form of at most 100 MiB.
- `export` does not write a value that is spelled out in a header or form field with a secret name. It writes the name of a variable instead and says so. Generated code reads variables from the environment. `import` stops at a curl option it does not know and reports those that have no effect. Shell variables such as `"$TOKEN"` become `{{TOKEN}}`.
- In the window, sending, unpacking and formatting happen in the background. Cancelling closes the connection.
- `--timeout` covers everything from the name lookup to the last byte of the body.
- A file is first written under a temporary name and then renamed, so an interrupted save does not damage the old one. Only the owner can read the files.
- If the server answered, the exit code is 0, even for 404 or 500. Errors with the connection, timeout, size or input, and an expectation that is not met, give a code other than 0.

| File | Task |
| --- | --- |
| `cli.rs`, `commands.rs`, `commands/` | Arguments and commands |
| `app_bundle.rs` | Opening with a double click on macOS |
| `workspace.rs`, `store.rs` | The request folder and its files |
| `request.rs`, `address.rs`, `form.rs` | Checking the request, address and form |
| `auth.rs`, `graphql.rs` | Login and GraphQL body |
| `rule.rs`, `rule/`, `json_path.rs` | Capturing values and expectations |
| `runner.rs`, `session.rs`, `cookies.rs` | Sending and applying the rules, what is carried between requests |
| `history.rs`, `compare.rs`, `calendar.rs` | Kept responses, comparison, dates |
| `code.rs`, `code/` | Generating code |
| `collection.rs`, `collection/`, `importer.rs` | OpenAPI and Postman files |
| `private_file.rs`, `limited_read.rs` | Safe writing and limited reading |
| `env_file.rs`, `template.rs` | Environment file and filling in `{{variables}}` |
| `transport.rs`, `transport/` | Sending, redirects, compression, limits for time and size |
| `curl.rs`, `curl/`, `shell_words.rs` | To and from curl commands |
| `display.rs`, `mask.rs`, `secrets.rs` | Output, hiding by name and finding known secrets |
| `gui.rs`, `gui/` | The window. `notebook.rs`, `command_line.rs`, `capsule.rs`, `json_tree.rs`, `draft.rs`, `environment.rs` and `exchange.rs` do not depend on it, `workbench/` does the work of the buttons, `view/` only draws |

The tests run the real program against a fake server on `127.0.0.1`, on a port chosen by the system. The icons in the window come from [Lucide](https://lucide.dev) (ISC licence) and are built into the program. The state logic of the window is tested without a window by `cargo test --features gui`.

## Limits

- **Windows:** The tests run on GitHub's Windows Server 2022 machine. The window was opened there without a graphics card and a picture of it checked, but nobody has used it by hand. HTTPS, the certificate store of Windows, the file dialog and the clipboard were not tried.
- On Windows the request, environment, session and history files get the access rights of their folder. Your user profile is closed to others, but another folder, chosen with `--dir` or `ERRAND_API_DIR`, may be open to them.
- On Windows, names of devices such as `con` and `nul`, and names that end with a dot, cannot be used for requests.
- The curl command written by `export` is for the shells of macOS and Linux. `cmd.exe` and PowerShell do not run it as it is.
- **Tried on macOS** (macOS 27.3, Apple M4): the command line against fake servers on `127.0.0.1`, with all methods, forms, redirects, compression, large and slow responses, broken connections, sessions, history and Ctrl+C. A self-signed certificate was refused. The window was tried in light and dark, narrow and wide, with its menus and the Cmd shortcuts.
- **Not tried on macOS:** a local certificate that is trusted in the Keychain, copying to the clipboard and taking curl from it in the window, choosing a file in the file dialog (it opens and can be closed) and mouse clicks. The buttons were tried with the keyboard and through accessibility. Older versions of macOS were not tried. The Intel half of the Mac package was only started with Rosetta, never used on a real Intel Mac.
- The window was tried by hand on Linux on a virtual display (Xvfb) with its earlier look, and not yet with its new look. It was never tried in a Wayland session. There is no automatic test of its appearance.
- The window shows at most the first 1 MiB of a response and splits very long lines. Copy takes the whole body.
- The tree shows at most 50,000 lines, and the search covers only those.
- A secret written out in the address, the field at the top or the body is visible in the window. The body of the response is not masked either.
- Requests saved on the command line while the window is open appear after "Read the folder again" in the menu at the top right.
- Environment files are not edited in the window but with a text editor. A value set in the window ends with the session.
- Choosing the file for an import in the window was not tried to the end. The `import-file` command, which does the same work, was tried.
- Cancelling does not interrupt the name lookup or the connection attempt. The window is free at once, but the attempt can go on in the background until `--timeout` is over.
- HTTPS is not part of the automatic tests. It was tried by hand on Linux with a local `openssl` server: an untrusted certificate was refused and a trusted one accepted. On macOS only the refusal was tried.
- Secrets typed directly after `-H` or `-d` end up readable in the history of your shell and in the request file. A variable avoids this. `default.env` is not encrypted. `chmod 600` can protect it.
- The body of a response is not masked. A secret in a header or parameter with an ordinary name, and parameter names that are percent-encoded twice, are not recognised either.
- Secrets written out inside a body stay readable in the output of `export`.
- Characters outside ASCII in the path and query of an address are percent-encoded, and existing codes such as `%20` are kept. A space is not encoded, it has to be written as `%20`. Host names outside ASCII are not accepted, the `xn--` form works.
- The value of a variable is inserted as it is, unless `|url` or `|json` is given. Variables inside variables are not resolved, and there is no way to write a plain `{{`.
- The body of `-d` is UTF-8 text only. Binary files can be uploaded with a form. There is no HTTP/2.
- A JSON path points to a single value: `$.a[0]["b c"]`. There are no wildcards, slices or filters. For a header with several values, rules look at the first.
- The `Domain` attribute of cookies is ignored, so no cookie goes to subdomains.
- Known secrets shorter than 4 characters are not looked for in the history, because unrelated text would be hidden too. On the other hand, an ordinary value such as `password=test` becomes `***` wherever it appears. A secret that the program does not know (a new token that the server sends in a field with an ordinary name, a kept cookie echoed in the body) or that was converted (a hash, compression) is not recognised. `--no-history` is meant for such requests.
- Swagger 2 files and Postman scripts are not imported. A `$ref` on the network is not followed in OpenAPI. What cannot be imported is reported item by item.
- There is no schema reading or completion for GraphQL, no conditions or loops for requests, no OAuth flow and no WebSocket.
- When JSON with a repeated key is shown, only the last value stays.
- Proxy variables such as `HTTPS_PROXY` and `NO_PROXY` are respected, but nothing was tried with a proxy.
