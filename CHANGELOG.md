# Changelog

## 1.5.5 – not released yet

* **Windows: new versions are installed by the normal installer.** VersoloPDF
  still looks for a new version and downloads it (only with your consent),
  checks the publisher's signature and then opens the installer, visible for
  you, and closes. It no longer unpacks packages, replaces its own program
  files or starts a hidden second copy of itself
* The step from 1.5.4 or older to this version has to be made once by hand:
  download and run the installer
* Windows: the download uses the system's own HTTP library instead of
  starting `curl`
* Windows: the **protected PDF engine always runs straight from the program
  folder**, nothing is copied into the user's folder any more. Where the
  program folder cannot be shared with the sandbox (e.g. on a USB stick
  formatted with FAT), the engine runs unprotected inside the program;
  Einstellungen › Sicherheit shows that
* If the protected PDF engine cannot be started, VersoloPDF no longer tries
  again for every document and preview
* The package for use without installing is now called
  `…-windows-x64-portable.zip`. It only tells you about new versions
* The release installer is built and tested on GitHub's computers

## 1.5.4 – 2027-01-01

* **Security update of the PDF engine**: PDFium chromium/8206 fixes a buffer
  overflow when drawing characters (CVE-2026-153142)
* Updated libraries (each release at least 14 days old), among them the
  library for digital signatures (ecdsa 0.17.1)

## 1.5.3 – 2026-12-15

* **"Seiten einfügen"** now starts with the target "Vor" and "Erste" (before
  the first page) instead of after the current page
* "Seiten einfügen": **"Als Voreinstellung speichern"** keeps the chosen page
  range and target, so the dialog opens with them from then on;
  "Zurücksetzen" goes back to the standard. The chosen file is not stored
* Updated components (each release at least 14 days old): PDFium
  chromium/8193 and several libraries

## 1.5.2 – 2026-12-05

* Windows: installed copies start the **protected PDF engine straight from
  the program folder**. The installer shares that folder with the engine's
  sandbox (read and execute, as Windows does for "Program Files"), so the
  program no longer copies the engine into the user's folder and changes no
  file rights at run time. Copies left there by earlier versions are removed.
  This avoids a behaviour that virus scanners may find suspicious and saves
  time when the first document is opened. The zip package keeps the old way
* The log notes how long preparing and starting the PDF engine took
* **Long file names no longer push the other tabs out of sight**: tab captions
  are shortened in the middle (start and file extension stay visible); the
  full name appears when the mouse rests on the tab
* Updated components (each release at least 14 days old): PDFium
  chromium/8165 and many libraries; an unused library was removed
* New release check `scripts/check.sh`: secret scan, vulnerability scan of
  the libraries, age and licences of the libraries, static analysis for
  Windows, macOS and Linux, and all tests including hundreds of damaged PDFs

## 1.5.1 – 2026-11-22

* Windows: **"In den Papierkorb werfen"** failed with "Das angegebene
  Pfadformat wird nicht unterstützt". The file now goes to the recycle bin
  through Windows itself (no PowerShell any more); where a drive has no
  recycle bin, Windows asks before deleting the file for good
* **Error messages can be copied**: the text can be selected, and
  "Kopieren" or Ctrl+C copies the whole message. The error log now holds
  the whole message (the home folder shortened to "~"), not only its first
  line
* The error log notes the protected start of the PDF engine once per run
  instead of once per opened file and preview

## 1.5.0 – 2026-11-13

* **Windows installer** (`…-windows-x64-setup.exe`): installs VersoloPDF for
  the current user (no administrator rights) or for all users, with a start
  menu entry, an optional desktop icon, the file association for PDF files as
  an option, and an uninstaller. The zip package without installation stays
* **File association**: *Einstellungen › Dateizuordnung* makes VersoloPDF the
  program that opens PDF files and VersoloPDF session files on a double click,
  or removes that again – on Windows (where the system asks the user to
  confirm in its "Standard-Apps" settings if another program was chosen
  before), on macOS and on Linux. Double-clicked session files open their
  documents
* **Updates, reworked for safety**:
  * packages are signed with **minisign** (Ed25519, password-protected key
    kept only on the developer's own computer); the signed comment binds
    system and version, and only newer versions are accepted
  * the **installed** program checks and installs the update, never the
    downloaded program; the package is locked while it is checked and
    unpacked into a protected folder; administrator rights only where the
    program folder needs them, and the new version starts without them
  * downloads go into a private folder of the user; old ones are removed
  * VersoloPDF **asks once** whether it may look for new versions; nothing
    goes online before. *Einstellungen › Neue Version*: look at every start,
    daily, weekly or never; when a version is found just say so, download it
    and offer to install it, or install it when VersoloPDF closes; skip a
    version; installed version and kind of installation are shown
  * before installing, every document with unsaved changes is asked about
  * this version is signed both ways so that versions up to 1.4 can update
    to it
* Newest components (this once also releases younger than 14 days, for their
  security fixes): PDFium chromium/8152, egui/eframe 0.37, pdfium-render
  0.9.5, lopdf 0.47 and all other libraries; Rust 1.95 or newer is needed to
  build

## 1.4.0 – 2026-11-10

* **Protected mode**: PDFium, the C++ engine that reads and draws the
  documents, no longer runs inside the program. Every open document is read
  by its own helper process that is locked down before it sees the file –
  on Windows an AppContainer in a job (no access to the user's files or the
  network, no further processes), on macOS the macOS sandbox, on Linux
  Landlock and seccomp. Even a malicious PDF that exploits an unknown flaw
  in PDFium cannot reach the user's files, the network or other programs. A
  crashed or hanging helper is replaced. Shown and switchable under
  Einstellungen › Sicherheit (on by default)
* **Signed updates**: the update only installs packages signed with the
  project's update key (ECDSA P-256; the private key is not on GitHub).
  Version and system are signed with the checksum, so an older or foreign
  package cannot be passed off as the new one
* Forms: **properties of form fields** in the right pane – name, tooltip
  ("QuickInfo"), required, read only; for text fields a text given in
  advance, multi-line, password, maximum length, font (Helvetica, Helvetica
  bold, Times, Courier), size (or automatic), colour, alignment, border and
  background; for lists and combo boxes the items and the preselected one.
  Changes apply at once and are one undo step each. A new field is selected
  with its properties shown; a double click in "Felder auswählen" shows them
  too
* Forms: **"Ausfüllen"** on the Form tab switches to filling in (hand tool,
  fields highlighted); **Tab / Shift+Tab** go to the next / previous text
  field; the text selection tool fills in fields too. "Formulare ausfüllen"
  (one PDF per CSV row) is now called "Serienformulare aus CSV"
* Start › **"Auswahl"**: one click gives the selection pointer (the arrow
  below opens the menu as before); a frame takes the page content and also
  comments and form fields, which then move and are deleted together.
  "Objekte bearbeiten" works the same way (upper part: the tool, arrow: the
  filter)
* Start › Hinzufügen › **Text hinzufügen**: the text is typed in place and
  then stays selected – it can be moved, resized and turned at once. The
  right pane shows font, size, bold/italic, alignment and colour (also for
  any selected text), position and size, and turning by 90° or any angle
* The search pane no longer grows wider by itself
* The "Schreibmaschine" tool shows its font size in the right pane
* PDFium chromium/8125 (newest release that is at least 14 days old) and
  current libraries. Not yet: egui 0.37 (larger change of the user
  interface library, follows in a later version)

## 1.3.1 – 2026-11-06

* macOS: updates install again when macOS runs VersoloPDF from a hidden
  read-only copy ("App Translocation", for a downloaded app that was not
  moved with the Finder): the update goes to the place where the app
  really is. Before, it failed with "Read-only file system" even after the
  administrator password. If that place cannot be found, VersoloPDF says
  how to move the app into "Programme".

## 1.3.0 – 2026-11-06

* macOS: the menu bar of the Mac (VersoloPDF, Ablage, Bearbeiten,
  Darstellung, Dokument, Kommentare, Fenster, Hilfe) with VersoloPDF's
  commands, the usual Mac keys (⌘, for the settings, ⌘Q, ⌃⌘F), "Dienste",
  hiding the program and the search field in "Hilfe"; entries that are not
  possible right now are greyed out, switched on ones are ticked
* macOS: shortcuts are shown with ⌘ ⇧ ⌥ instead of "Strg"
* macOS: "Per E-Mail senden" works again with Apple Mail – the files are
  handed to Mail, which starts a new message with them attached (before,
  Mail did not open)

## 1.2.0 – 2026-11-05

* **VersoloPDF for macOS**: one app for Apple chips and Intel (macOS 11 or
  newer), built and tested on a Mac by GitHub Actions
  * printing through the macOS print dialog, with the printer and copies
    chosen in VersoloPDF preselected and all options of the printer
  * "Per E-Mail senden" opens a new message in Apple Mail or Outlook with the
    files attached
  * "Vorlesen" uses the voice of macOS, with the chosen volume
  * text recognition with the recognition built into macOS (no extra
    program needed; Tesseract can still be chosen)
  * PDFs opened in the Finder (double click, "Öffnen mit", Dock) open as
    tabs, also while VersoloPDF already runs
  * new versions install themselves (an administrator's password is asked
    for if the Applications folder is protected)
  * signing with digital IDs from the keychain; the private key stays there
* `scripts/fetch-pdfium.sh` also runs with the bash of macOS

## 1.1.2 – 2026-11-05

* Updates install reliably: the new version copies itself into the program
  folder (no console windows any more); a protected folder such as
  "C:\Programme" makes Windows ask for administrator rights once. Files of
  the running version are put aside and removed by the next start.
* Help › "Check for updates" opens the update page and starts the search
  instead of opening the web site

## 1.1.1 – 2026-11-05

Security and maintenance update:

* PDFium (the PDF engine) updated from chromium/7881 (June 2026) to
  chromium/8111 (October 2026) with the security fixes of these months
* lopdf (reads and writes the PDF structure) updated to 0.46
* About 60 further libraries updated to their newest versions that are at
  least 14 days old; all licences checked again
* The release checklist now always includes checking PDFium and all
  libraries for newer versions

## 1.1.0 – 2026-11-05

* **New name: VersoloPDF** (formerly MrPDF). Settings, digital IDs, recovery
  copies and the error log of the old name are taken over at the first
  start; sessions saved as `.mrpdfsession` still open.
* Certify documents (first signature with the allowed later changes:
  none, filling in forms and signing, or also comments)
* Time stamps (RFC 3161): signatures can get a time stamp of a time stamp
  authority, and "Protect › Time stamp" adds a document time stamp; only a
  hash value is sent. "Check signatures" shows certifications and time
  stamps. Settings › Signatures: the authority and the default.
* Barcode form field: a QR code of any text or web address (own encoder,
  error correction level M, checked with an independent reader)
* Layers: the "Ebenen" pane switches the layers of a document (saved as the
  document's default view, undoable)
* Snapping to objects: drawing snaps to the edges of text, images and
  graphics (View › Snap › To objects)
* Split pages at guides: the split dialog takes the guides as split lines
* Read aloud in the Accessibility tab
* Greyed-out placeholders removed: cloud and SharePoint places, JavaScript
  console and settings, web page and e-mail to PDF, scanning and scan
  cleanup, panes and settings categories without function, thin lines,
  word highlighting while reading aloud

## 1.0.0 – 2026-11-05

First public release. Everything below is new in this version:

* Viewing (tabs, layouts, zoom, high-zoom tiles, dark mode, full screen)
* Navigation (thumbnails with drag & drop, bookmarks incl. editing, links)
* Text selection, copy and full-text search
* Comments: text markup, notes, text boxes, shapes, lines/arrows, freehand,
  stamps, image stamps; editing, moving, deleting, comment list, flattening
* Forms: text fields, check boxes, radio buttons, choice fields
* Pages: rotate, delete, insert blank/from file, extract, reorder
* Security: AES-256 password protection, permissions, attachments
* Document properties, image export, printing, undo/redo
* German and English user interface
* Ribbon with 13 tabs in the familiar layout, quick command search (Ctrl+.)
* More comment tools: typewriter, callout, polygon, cloud, eraser,
  measurements, file attachment, area highlight, replace/insert text;
  comment summary, XFDF import/export, delete all comments
* Form designer: create, move and delete fields; reset; XFDF form data
* Document structure: merge, split, duplicate, replace, swap, reverse,
  find duplicates, crop, resize, margins, watermark, background,
  header/footer, Bates numbering, page labels
* Page dialogs: page range / target / unit pickers,
  presets and live previews; insert from clipboard, images, text and RTF;
  delete blank pages; several pages per sheet; split documents and pages;
  overlay pages; crop with handles, remove cropped content, trim white
  margins; page marks that can be removed and managed later; Bates for several
  files; page label ruler; "Fit content" (Ctrl+3)
* Secure redaction (mark, search and redact, apply)
* Bookmark tools and table of contents
* Review and convert: word count, document comparison, accessibility report,
  new document from files, contents to images, grayscale, text/Word export
* File backstage: recent files with pins, sessions, recovery, PDF optimizer
  (images, fonts, embedding all or only form fields / markup comments,
  hidden layers, clean-up), space usage, own print dialog, document
  properties, settings dialog
* Images in GIF, TIFF, WebP, PBM/PGM/PPM, TGA and ICO can be opened and
  inserted; page export also as GIF, WebP and PBM/PGM/PPM
* Digital signatures: sign with a digital ID (.pfx/.p12 or a new self-signed
  one), visible, invisible or into an existing signature field (PAdES,
  appended as incremental update); check signatures, hint when opening a
  signed document and when saving breaks signatures
* Keyboard operation of the ribbon with key tips (Alt or F10)
* Error log and crash reports ("Hilfe › Fehlerprotokoll öffnen")
* Modern look as default (system font, outline icons, fixed dialog buttons)
* Compacter ribbon that can be collapsed and pinned as in office programs
  (corner button, double click on a tab, Ctrl+F1); a collapsed ribbon shows
  a tab's commands over the document until one is used
* The ribbon has the same height on every tab and in every window width (the
  document no longer jumps); the tab names no longer move on hover
* "Move to: New window" starts a separate VersoloPDF with the full ribbon for the
  document (unsaved changes are asked about first)
* Form buttons: name, caption and action (reset form, open a web address,
  go to a page, next/previous page) are chosen when the button is drawn, and
  a click while filling in runs the action; umlauts in field captions and
  list entries are written correctly (they appeared as garbage before)
* Saving own dialog settings: the list stays open while the name is typed;
  Enter saves, ✕ deletes an entry
* Settings › Signatures: defaults for reason, location, contact and the
  corner of a visible signature
* Settings › Updates: looks for the newest release on GitHub (by hand or once
  a day at start); on Windows it downloads the package, checks its SHA-256
  checksum, installs it and restarts VersoloPDF
