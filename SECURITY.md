# Security policy

## Reporting a vulnerability

Please report security problems privately through GitHub ("Security" tab of
the repository, "Report a vulnerability") instead of opening a public issue.
You will get an answer within a few days.

## Security design

VersoloPDF opens files from untrusted sources, so it is built defensively:

* **Memory safety** – the application is written in Rust. `unsafe` code is
  denied crate-wide; the only exceptions are small, reviewed modules that call
  operating system functions (Win32, macOS, Linux sandbox set-up).
* **Protected mode (sandbox)** – PDFium, the C++ engine that reads and draws
  the documents, does not run inside the program. Every open document gets
  its own helper process (`versolopdf-engine`, a small program of its own that
  contains only the PDF engine) that only
  receives that document and answers requests over a pipe; every answer is
  size-checked and decoded by safe Rust code (`src/engine/`). The helper is
  locked down before it sees a document:
  * Windows: AppContainer without capabilities (no access to the user's
    files, registry or the network; low integrity), a job object (no further
    processes, memory limit, no clipboard/desktop access, killed with the
    program) and hardening policies (no dynamic or remote code, strict
    handles, only system fonts, extension points disabled).
  * macOS: the macOS sandbox (Seatbelt) with a deny-by-default profile: only
    fonts and system libraries can be read; no writing, network or new
    processes.
  * Linux: Landlock (only font folders readable, nothing writable) and a
    seccomp filter (no sockets, no new processes, no ptrace, no mounts).
  A crashed or hanging helper (3 minutes) is ended and replaced; a document
  that crashes its helper repeatedly is given up. Tests (`tests/engine.rs`)
  check on every system that the helper cannot read a user file, write a
  file, connect to a server or start a program. The status is shown under
  Einstellungen › Sicherheit.
* **PDF parsing** – rendering, text extraction and form handling are done by
  PDFium, the engine used and fuzzed continuously by Google Chrome, inside the
  sandbox described above. Structural edits use `lopdf` (pure Rust) with a
  limit on decompressed stream sizes (protection against "decompression
  bombs"); parser panics are caught and turned into errors.
* **Signed updates** – the built-in update only installs packages that carry a
  valid [minisign](https://jedisct1.github.io/minisign/) signature (Ed25519)
  of the project's update key. The public key is compiled into the program
  (`keys/update-key.pub`), never read from a file or setting; the secret key
  is password-protected and never leaves the developer's own computer (not on
  GitHub, not in CI, not in a cloud folder). The signed comment names system
  and version (`versolopdf-windows-setup 1.5.5`), and only a version newer than the
  running one is accepted, so an older or foreign package cannot be passed off
  as the new one. Packages are downloaded into a private folder of the user
  (`%LOCALAPPDATA%\VersoloPDF\updates`, `~/Library/Caches/VersoloPDF/updates`)
  and checked.
  * Windows: the package is the normal installer. VersoloPDF locks the file
    against changes, checks the signature again, starts the installer visibly
    and closes; the installer inherits the lock and keeps it while it runs.
    Only the installer replaces program files, with administrator rights only
    for an installation for all users. VersoloPDF starts no other programs
    for an update and uses the system's HTTP library (WinHTTP, HTTPS only).
    The package for use without installing is never updated by the program.
    The Windows files carry no Authenticode signature, so Windows and
    protection software do not know the publisher.
  * macOS: the **installed** program, never the downloaded one, installs the
    update: it opens the package so that nobody can change it, checks the
    signature again with its own built-in key, unpacks it into a folder next
    to the app and replaces the app, with administrator rights only where the
    folder is protected.

  Nothing goes to the network before the user agreed once, and then only the
  project's release list is asked for. Versions up to 1.4 used an ECDSA P-256
  signature (`.sig`); only the macOS package still carries it.
* **File association** – VersoloPDF registers itself for PDF and session files
  only when the user asks for it (installer option or *Einstellungen ›
  Dateizuordnung*), for the current user, and removes the registration again
  when uninstalled.
* **No active content** – JavaScript, launch actions, embedded executables and
  remote content are never executed. PDFium is built without V8/XFA.
* **Links** – only `http`, `https` and `mailto` links can be opened, and only
  after the user confirmed the exact address.
* **Library loading** – PDFium is loaded from an absolute path next to the
  executable only, never through the system search path (no DLL hijacking).
* **Resource limits** – files above 2 GiB are refused, bitmaps are limited in
  size and undo history is capped in memory.
* **Safe saving** – documents are written to a temporary file and atomically
  renamed, so a failure never destroys the original.
* **Supply chain** – dependencies are pinned in `Cargo.lock`, only releases
  older than 14 days are accepted (`scripts/check-release-age.py`), licences
  are checked (`scripts/check-licenses.py`), and the PDFium download is
  verified against pinned SHA-256 checksums (`scripts/fetch-pdfium.sh`).
* **Imported files** – XFDF (comments, form data) is parsed with `quick-xml`,
  which never loads external entities or DTDs; files are size-limited. Images
  are decoded with size and memory limits; bookmark lists are size-limited.
* **Redaction** – applying redactions replaces every affected page by an
  image with the marked areas painted black, removes the redaction marks and
  rewrites the whole file without its revision history, dropping objects that
  are no longer used. Removed text therefore cannot be recovered from the
  saved file. (Text in other places, e.g. comments, bookmarks or metadata, is
  not touched and should be checked separately.)

## Prüfprotokoll

Vor jedem Release läuft `scripts/check.sh` auf dem Linux-Entwicklungsrechner,
dazu die Tests unter Windows und macOS auf GitHub Actions.

### 1.5.5 (in Arbeit)

Anlass: Am 1.1.2027 hat eine Schutzsoftware (CrowdStrike) einen Windows-PC
nach dem Selbst-Update von 1.5.3 auf 1.5.4 isoliert. Die genaue Meldung liegt
nicht vor. Hinweise auf Schadsoftware gab es nicht, Prüfsummen und Signaturen
der Pakete waren richtig. Auffällig war das Verhalten des Programms:

* Selbst-Update mit `curl`, `tar`, verstecktem Ordner, unsichtbarem zweitem
  Start und Austausch der eigenen Programmdateien. Ersetzt durch den normalen,
  sichtbaren Installer.
* Kopie des PDF-Kerns in den Benutzerordner und geänderte Ordnerrechte. Die
  Korrektur in 1.5.2 wirkte nur nach dem Installer, nicht nach einem
  Selbst-Update. Die Kopie gibt es nicht mehr.
* 22 Startversuche des PDF-Kerns in drei Sekunden nach "Zugriff verweigert".
  Jetzt bleibt es bei einem Versuch je Programmstart.

Stand der Prüfungen vom 2.1.2027 (vor der Veröffentlichung zu wiederholen):

| Prüfung | Werkzeug | Ergebnis |
| --- | --- | --- |
| Geheimnisse in der Git-Historie | Mustersuche in `scripts/check.sh` (gitleaks nicht installiert) | bestanden |
| Schwachstellen der Bibliotheken | `cargo audit` | bestanden, vier begründete Ausnahmen (siehe 1.5.4) |
| Alter der Bibliotheken (mindestens 14 Tage) | `scripts/check-release-age.py` | bestanden |
| Lizenzen | `scripts/check-licenses.py` | bestanden |
| Statische Analyse | `cargo clippy` für Linux, Windows, macOS | bestanden |
| Tests mit beschädigten und manipulierten PDFs | `tests/robustness.rs`, `tests/engine.rs` | bestanden |
| Tests unter Windows und macOS | GitHub Actions | offen |

Offen: Die Windows-Dateien haben weiterhin kein Zertifikat (Entscheidung vom
2.1.2027). Ob eine Schutzsoftware die neue Fassung ohne Meldung zulässt, ist
nicht bewiesen; eine Freigabe muss die zuständige IT erteilen.

### 1.5.4 (2027-01-01)

| Prüfung | Werkzeug | Ergebnis |
| --- | --- | --- |
| Geheimnisse in der Git-Historie | Mustersuche in `scripts/check.sh` (gitleaks nicht installiert) | bestanden |
| Schwachstellen der Bibliotheken | `cargo audit` | bestanden, siehe Anmerkungen |
| Alter der Bibliotheken (mindestens 14 Tage) | `scripts/check-release-age.py` | bestanden |
| Lizenzen | `scripts/check-licenses.py` | bestanden |
| Statische Analyse | `cargo clippy` für Linux, Windows, macOS | bestanden |
| Tests mit beschädigten und manipulierten PDFs | `tests/robustness.rs`, `tests/engine.rs` | bestanden |
| Tests unter Windows und macOS | GitHub Actions | bestanden (Windows, auch mit Kern im Programmordner, und macOS) |

Anmerkungen:

* CVE-2026-153142 (PDFium, Pufferüberlauf beim Zeichnen von Schriftzeichen,
  Schweregrad hoch, gemeldet am 15.12.2026): PDFium chromium/8193 in
  Version 1.5.3 enthält die Korrektur nicht (Quellcode von
  `CFX_Face::RenderGlyph` verglichen). Behoben mit chromium/8206 vom
  9.12.2026. Ob der Fehler über eine PDF-Datei in VersoloPDF auslösbar ist,
  wurde nicht untersucht; vorsorglich wird davon ausgegangen. Der
  abgeschottete PDF-Kern begrenzt die Folgen.
* RUSTSEC-2026-0675 (ecdsa) ist mit 0.17.1 behoben, die Ausnahme ist entfernt.
* RUSTSEC-2026-0724, -0740, -0752 (zbus) und -0741 (zvariant), Schweregrad
  mittel: Nachrichten über D-Bus können ein Programm vom D-Bus trennen, zum
  Absturz bringen, blockieren oder viel Speicher belegen. Beide Bibliotheken
  sind nur in der Linux-Fassung enthalten, nicht in den Paketen für Windows
  und macOS. Die Korrekturen sind nach der 14-Tage-Regel erst später erlaubt:
  zvariant 5.15.2 (29.12.2026) ab dem 12.1.2027, zbus 5.19.3 (31.12.2026) ab
  dem 14.1.2027. Bis dahin in `.cargo/audit.toml` begründet ausgenommen.
  -0752 wurde erst am Tag der Veröffentlichung gefunden.
* Die zurückgezogenen Versionen von pin-project-lite und serde sind ersetzt.
* moxcms bleibt bei 0.8.1, weil 0.8.2 eine zu neue Bibliothek (pxfm 0.2.5)
  verlangt.
* Nicht mehr gepflegt: chrono, zbus_names, zvariant, zvariant_derive
  (unverändert, siehe 1.5.2).

### 1.5.3 (2026-12-15)

| Prüfung | Werkzeug | Ergebnis |
| --- | --- | --- |
| Geheimnisse in der Git-Historie | Mustersuche in `scripts/check.sh` (gitleaks nicht installiert) | bestanden |
| Schwachstellen der Bibliotheken | `cargo audit` | bestanden, siehe Anmerkungen |
| Alter der Bibliotheken (mindestens 14 Tage) | `scripts/check-release-age.py` | bestanden |
| Lizenzen | `scripts/check-licenses.py` | bestanden |
| Statische Analyse | `cargo clippy` für Linux, Windows, macOS | bestanden |
| Tests mit beschädigten und manipulierten PDFs | `tests/robustness.rs`, `tests/engine.rs` | bestanden |
| Tests unter Windows und macOS | GitHub Actions | bestanden (Windows, auch mit Kern im Programmordner, und macOS) |

Anmerkungen:

* RUSTSEC-2026-0675 (ecdsa) ist begründet ausgenommen, siehe Nachprüfung.
  Wechsel auf 0.17.1 ab dem 23.12.2026.
* RUSTSEC-2026-0620 (curve25519-dalek) ist mit 5.1.0 behoben, die Ausnahme
  ist entfernt.
* pin-project-lite bleibt bei 0.2.17; 0.2.19 ist ab dem 16.12.2026 erlaubt
  (siehe Anmerkung zu 1.5.2).
* Nicht mehr gepflegt: chrono, zbus_names, zvariant, zvariant_derive
  (unverändert, siehe 1.5.2).

### Nachprüfung nach dem Release 1.5.2 (2026-12-15)

* RUSTSEC-2026-0675 (ecdsa 0.17.0, gemeldet am 9.12.2026, Schweregrad hoch):
  Beim Signieren mit der Kurve P-521 kann der private Schlüssel bekannt
  werden. **VersoloPDF ist nicht betroffen:** Es verwendet nur P-256 und
  P-384, die in der Meldung ausdrücklich als nicht betroffen genannt sind;
  P-521 ist nicht enthalten. Die Korrektur 0.17.1 ist vom 9.12.2026 und nach
  der 14-Tage-Regel ab dem 23.12.2026 erlaubt. Bis dahin in
  `.cargo/audit.toml` begründet ausgenommen.
* Korrektur zum Protokoll 1.5.2: Unter Windows schlug der Oberflächentest
  `print_dialog_warns_about_cut_pages` fehl. Der Ablauf auf GitHub meldete
  trotzdem Erfolg, weil Fehler in diesem Schritt ignoriert wurden. Ursache
  ist der Test, nicht das Programm: Er erwartete A4, verwendet aber das
  Papier des Standarddruckers, auf dem GitHub-Rechner offenbar US Letter. Der Test ist
  jetzt vom Drucker unabhängig, und Fehler in diesem Schritt werden nicht
  mehr ignoriert.
* Die Geheimnissuche in `scripts/check.sh` fand ihr eigenes Suchmuster in der
  Git-Historie (Fehlalarm). Behoben, keine echten Funde.

### 1.5.2 (2026-12-05)

| Prüfung | Werkzeug | Ergebnis |
| --- | --- | --- |
| Geheimnisse in der Git-Historie | Mustersuche in `scripts/check.sh` (gitleaks nicht installiert) | bestanden, keine Funde |
| Schwachstellen der Bibliotheken | `cargo audit` | bestanden, siehe Anmerkungen |
| Alter der Bibliotheken (mindestens 14 Tage) | `scripts/check-release-age.py` | bestanden |
| Lizenzen | `scripts/check-licenses.py` | bestanden |
| Statische Analyse | `cargo clippy` für Linux, Windows, macOS | bestanden, keine Warnungen |
| Tests mit beschädigten und manipulierten PDFs | `tests/robustness.rs`, `tests/engine.rs` | bestanden |
| Tests unter Windows und macOS | GitHub Actions | bestanden bis auf einen Oberflächentest unter Windows (siehe Nachprüfung) |

Anmerkungen zu `cargo audit`:

* RUSTSEC-2026-0620 (curve25519-dalek 5.0.0, Rechenfehler im AVX-512-Teil):
  betrifft nur `ed25519-dalek`, das ausschließlich in den Tests verwendet
  wird, nicht im Programm; der AVX-512-Teil wird mit einem stabilen Compiler
  gar nicht gebaut. Die Korrektur 5.1.0 ist vom 29.11.2026 und nach der
  14-Tage-Regel ab dem 13.12.2026 erlaubt. Bis dahin in `.cargo/audit.toml`
  begründet ausgenommen.
* pin-project-lite 0.2.17 wurde vom Autor zurückgezogen, ebenso alle älteren
  Versionen. Die neue Version 0.2.19 (2.12.2026) prüft beim Übersetzen
  strenger und lehnt fehlerhafte Schreibweisen ab. Alle Bibliotheken lassen
  sich mit 0.2.19 für Linux, Windows und macOS übersetzen, nutzen also keine
  solche Schreibweise; damit ist das Ergebnis mit 0.2.17 gleichwertig. Der
  Wechsel auf 0.2.19 folgt, sobald sie 14 Tage alt ist (ab 16.12.2026).
* Als nicht mehr gepflegt gemeldet: chrono (über pdfium-render, für Datumsangaben in
  Metadaten) sowie zbus_names, zvariant, zvariant_derive (Bildschirmleser
  unter Linux, über egui). Keine bekannte Schwachstelle; Ersatz wird geprüft,
  sobald die Oberflächenbibliothek umstellt.

Offene Punkte: Ein eigenes Werkzeug für die Geheimnissuche (gitleaks) ist
noch nicht eingerichtet; bis dahin sucht `scripts/check.sh` nach typischen
Schlüssel- und Token-Mustern.
