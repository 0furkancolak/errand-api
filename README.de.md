<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="Logo von Errand API">

<h1>Errand API</h1>

Bewahrt HTTP-Anfragen in Textdateien auf, sendet sie der Reihe nach und prüft die Antworten, auf der Kommandozeile oder im Fenster.

[Website (Englisch)](https://errand-api.nafru.com/en/) | [Download](https://github.com/0furkancolak/errand-api/releases/latest) | [Sponsor](https://github.com/sponsors/nafrucom)

[English](README.md) | [Türkçe](README.tr.md) | Deutsch

[![Neueste Version](https://img.shields.io/github/v/release/0furkancolak/errand-api?label=Version)](https://github.com/0furkancolak/errand-api/releases/latest)
[![Status der CI](https://github.com/0furkancolak/errand-api/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/errand-api/actions/workflows/ci.yml)
[![Lizenz: Apache-2.0](https://img.shields.io/badge/Lizenz-Apache--2.0-blue)](LICENSE)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/ekran-koyu.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/ekran.png">
  <img src="docs/ekran.png" alt="Das Fenster von Errand API: links gespeicherte Anfragen in Ordnern, rechts die Anfrage list-orders, darunter die Antwort 200 OK mit drei bestandenen Prüfungen und dem JSON als Baum">
</picture>

## Ihre API-Anfragen stecken in einer App fest

Sie sammeln Anfragen in einem grafischen Client. Irgendwann verlangt er ein Konto, die Sammlung lebt getrennt vom Code, und niemand pflegt sie, wenn sich die API ändert. curl reicht für eine einzelne Anfrage, aber das Token aus der Anmeldung in den nächsten Aufruf zu übernehmen ist Handarbeit.

Errand API speichert jede Anfrage als lesbare TOML-Datei. Die Dateien können in Ihrem Repository liegen und erscheinen im Code-Review. Ein ganzer Ordner läuft von oben nach unten, übernimmt Werte aus einer Antwort in die nächste Anfrage und prüft das Ergebnis, auch in der CI. Ein Konto gibt es nicht, und Anfragen gehen nur an die Adressen, die Sie eingeben.

## Funktionen

- **Variablen.** Namen wie `{{base_url}}` werden beim Senden aus einer Umgebungsdatei gefüllt. Fehlt einer, nennt ihn die Fehlermeldung.
- **Ketten.** `--capture 'token = json $.token'` reicht einen Wert aus einer Antwort an die nächste Anfrage weiter.
- **Prüfungen.** `status 200`, `time < 500` oder `json $.total == 3`. Schlägt eine fehl, ist der Exit-Code nicht 0.
- **Import und Export.** Liest curl-Befehle, OpenAPI 3 und Postman 2. Schreibt curl, JavaScript (fetch), Python und Rust.
- **Was APIs brauchen.** Anmeldung mit Bearer, Basic und API-Schlüssel, GraphQL, Datei-Uploads, Cookies, Weiterleitungen und komprimierte Antworten.
- **Verlauf.** Bewahrt die letzten Antworten auf, maskiert bekannte Geheimnisse und vergleicht zwei Antworten.
- **Einstellbare Grenzen.** Zeitlimit und größte Antwort, standardmäßig 30 Sekunden und 10 MiB.
- **Ein Fenster.** Dieselben Dateien mit JSON-Baum, den Zeiten der einzelnen Phasen und hellem und dunklem Design.

## Installation

Alle Pakete enthalten das Fenster und den Befehl `errand-api`.

### macOS

Mit [Homebrew](https://brew.sh). Das Mac-Paket läuft auf Apple Silicon und Intel.

```sh
brew install --cask 0furkancolak/tap/errand-api
```

### Windows

Mit [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install errand-api
```

### Installationsdateien

Auf [der Seite der neuesten Version](https://github.com/0furkancolak/errand-api/releases/latest) liegen `.dmg` für den Mac, `-setup.exe` für Windows, `.deb` für Debian und Ubuntu und ein `.tar.gz` für andere Linux-Systeme. Das Mac-Paket ist signiert und von Apple freigegeben. Die Windows-Datei ist nicht signiert, deshalb warnt Windows beim Öffnen.

### Aus dem Quellcode

Mit einem aktuellen stabilen Rust (getestet mit 1.101) und einem C-Compiler:

```sh
git clone https://github.com/0furkancolak/errand-api
cd errand-api
cargo install --locked --path .                  # nur Kommandozeile
cargo install --locked --features gui --path .   # mit Fenster
```

Die Pakete, die Linux für das Fenster braucht, stehen in [der englischen Referenz](docs/usage.md#packages).

## Schnellstart

Variablen stehen in `~/.config/errand-api/default.env`, unter Windows in `%APPDATA%\errand-api\default.env`:

```
base_url=http://127.0.0.1:8000
password=demo-password
```

Danach speichern Sie zwei Anfragen und führen sie der Reihe nach aus:

```sh
errand-api save orders/sign-in '{{base_url}}/login' -d '{"password": "{{password|json}}"}' \
    --order 1 --capture 'token = json $.token' --expect 'status 200'
errand-api save orders/list '{{base_url}}/orders' --auth 'bearer {{token}}' \
    --order 2 --expect 'json $.total == 3'
errand-api run orders                       # sendet den Ordner und prüft die Antworten
errand-api history orders/list              # die aufbewahrten Antworten
errand-api export orders/list --as python   # die Anfrage als Python-Code
errand-api gui                              # dieselben Anfragen im Fenster
```

Die Anführungszeichen gelten für die Shells von macOS und Linux. In `cmd.exe` und Windows PowerShell 5 liest `--body-file` den Body stattdessen aus einer Datei. Im Fenster springt `Cmd+L` in das Feld oben, `Cmd+Enter` sendet und `Cmd+S` speichert (`Ctrl` unter Linux und Windows). `errand-api help` listet alle Befehle auf.

## Grenzen

- **Auf der Festplatte ist nichts verschlüsselt.** Umgebungsdateien, Anfragen und benannte Sitzungen kann lesen, wer Ihre Dateien lesen kann. Ein Geheimnis direkt hinter `-H` oder `-d` landet auch im Verlauf Ihrer Shell. Verwenden Sie stattdessen eine Variable.
- **Maskiert werden nur Geheimnisse, die das Programm erkennt.** Der Body einer Antwort erscheint unverändert. `--no-history` bewahrt nichts auf, und `errand-api history --clear` löscht den Verlauf.
- Unter Windows erhalten die Dateien die Rechte ihres Ordners. Ein Ordner außerhalb Ihres Profils kann für andere offen sein.
- Kein HTTP/2, kein WebSocket, kein OAuth-Ablauf, keine Skripte. Swagger-2-Dateien werden nicht importiert.
- Getestet unter macOS 27.3 auf einem Apple M4. Zwischenablage, Mausklicks, ein im Schlüsselbund vertrautes Zertifikat, ein echter Intel-Mac und ältere macOS-Versionen wurden nicht getestet.
- **Unter Windows hat es noch niemand von Hand benutzt.** HTTPS, Dateidialog und Zwischenablage wurden dort nicht getestet.
- Das heutige Aussehen des Fensters wurde unter Linux noch nicht getestet, Wayland noch nie. Auch mit einem Proxy wurde nichts getestet.

[Alle Grenzen](docs/usage.md#limits) (auf Englisch)

## Dokumentation

- [Ausführliche Referenz](docs/usage.md) (auf Englisch): alle Befehle und Optionen, das Dateiformat, die Maskierung und alle Grenzen
- [Änderungen](CHANGELOG.md) (auf Englisch)

## Mitmachen

Fehler und Ideen sind in [den Issues](https://github.com/0furkancolak/errand-api/issues) willkommen. `cargo test` führt die Tests aus. Sicherheitsprobleme gehören nicht in ein öffentliches Issue. [SECURITY.md](SECURITY.md) beschreibt die private Meldung.

## Unterstützung

Wenn Ihnen Errand API nützt, können Sie das Projekt über [GitHub Sponsors](https://github.com/sponsors/nafrucom) unterstützen. Alle Funktionen bleiben in jedem Fall kostenlos. Für alles andere gibt es [die Kontaktseite von Nafru](https://nafru.com/de/kontakt).

## Lizenz

[Apache-2.0](LICENSE). Die Lizenzen der enthaltenen Software stehen in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).
