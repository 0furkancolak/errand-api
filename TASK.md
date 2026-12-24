# api-client

HTTP isteği kaydeder ve gönderir (küçük Postman).

## Requirements

- Save a named request (method, URL, headers, body) to a readable file; list, send and delete saved requests.
- Variables such as `{{base_url}}` come from an environment file. An unknown variable is an error that names it.
- Print status, duration, headers and pretty JSON. Mask sensitive headers such as `Authorization` and `Cookie`.
- Timeouts and a response size limit, both configurable.
- Test against a local mock server.

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
