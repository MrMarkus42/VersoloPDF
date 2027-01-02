//! "Neue Version": looks for the newest VersoloPDF release on GitHub and, on
//! Windows and macOS, installs it. See SECURITY.md ("Signed updates").
//!
//! Trust comes only from a signature, never from where a file came from:
//! * Each package has a minisign signature (`….zip.minisig`, Ed25519) made
//!   with a password-protected key that exists only on the developer's own
//!   computer. The public key is built into the program
//!   (`keys/update-key.pub`), never read from a file or setting.
//! * The signed ("trusted") comment names system and version
//!   (`versolopdf-windows 1.5.0`); it must match the release, and only a
//!   newer version than the running one is accepted, so an old, genuinely
//!   signed package can't be passed off as an update.
//! * Downloads go into a private folder of the user.
//! * Windows: the package is the normal installer (Inno Setup, the same file
//!   as on the project page). Its signature is checked once more while the
//!   file is locked against changes, then it is started visibly and
//!   VersoloPDF closes. The installer alone replaces program files and asks
//!   for administrator rights where needed.
//! * macOS: the *installed* program, never the downloaded one, installs the
//!   update (`--install-update`, with administrator rights where the folder
//!   is protected). It opens the package, checks the signature again with its
//!   own key, unpacks it into a folder only it may write to, and replaces the
//!   whole bundle. The new version is started by the old one.
//! * Nothing goes to the network unless the user agreed (Einstellungen ›
//!   Neue Version); only the release list of the project is asked for.
//!
//! Windows downloads with its own HTTP library ([`crate::winhttp`]), macOS
//! with the system's `curl` (HTTPS only, sizes limited); `ditto` unpacks on
//! macOS.
//!
//! Versions up to 1.4 know an older signature (`.sig`, ECDSA P-256, see
//! [`verify_signature`]); only the macOS package still carries it.

use std::path::{Path, PathBuf};
#[cfg(not(windows))]
use std::process::Command;

use crate::error::{Error, Result};

/// GitHub repository ("owner/name") whose releases are used.
pub const REPOSITORY: &str = "MrMarkus42/VersoloPDF";

/// The public update key (minisign format), built into the program.
const UPDATE_KEY: &str = include_str!("../keys/update-key.pub");

/// Largest accepted release package.
const MAX_PACKAGE: u64 = 300 * 1024 * 1024;
/// Largest accepted signature file.
const MAX_SIGNATURE: u64 = 4096;
/// Largest accepted answer of the GitHub API.
const MAX_ANSWER: usize = 2 * 1024 * 1024;

/// A downloadable file of a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    /// Lower-case hex SHA-256 from GitHub ("digest"), if given.
    pub sha256: Option<String>,
}

/// The newest release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// Version without a leading "v" ("0.2.0").
    pub version: String,
    /// Release notes (Markdown text as written on GitHub).
    pub notes: String,
    /// The release page on GitHub.
    pub page: String,
    /// The Windows installer ("…-windows-x64-setup.exe").
    pub windows: Option<Asset>,
    /// Its checksum file ("….sha256"), used when GitHub gives no digest.
    pub windows_sha: Option<Asset>,
    /// Its minisign signature ("….minisig").
    pub windows_minisig: Option<Asset>,
    /// The macOS package ("…-macos.zip", the app for Intel and Apple chips).
    pub macos: Option<Asset>,
    pub macos_sha: Option<Asset>,
    pub macos_sig: Option<Asset>,
    pub macos_minisig: Option<Asset>,
}

/// The package for this system and its checksum file, if the release has one.
pub fn package_of(release: &Release) -> Option<(&Asset, Option<&Asset>)> {
    if cfg!(windows) {
        release.windows.as_ref().map(|a| (a, release.windows_sha.as_ref()))
    } else if cfg!(target_os = "macos") {
        release.macos.as_ref().map(|a| (a, release.macos_sha.as_ref()))
    } else {
        None
    }
}

/// The minisign signature of the package for this system.
pub fn signature_of(release: &Release) -> Option<&Asset> {
    if cfg!(windows) {
        release.windows_minisig.as_ref()
    } else if cfg!(target_os = "macos") {
        release.macos_minisig.as_ref()
    } else {
        None
    }
}

/// The start of the signed comment of this system's packages
/// ("versolopdf-windows-setup 1.5.5").
pub fn package_kind() -> &'static str {
    if cfg!(target_os = "macos") { "versolopdf-macos" } else { "versolopdf-windows-setup" }
}

// ---------------------------------------------------------------------------
// minisign signatures

/// Is a real update key built into this program? (A build without one never
/// looks for or installs updates.)
pub fn key_configured() -> bool {
    minisign_verify::PublicKey::decode(UPDATE_KEY).is_ok()
}

fn signature_error(why: &str) -> Error {
    Error::Invalid(format!("Update-Signatur ungültig: {why}. Die Datei wurde NICHT installiert."))
}

/// Checks the package read from `data` against the minisign signature text
/// `signature` with the public key `key`. The signed comment must be exactly
/// "`kind` `version`". Only the current, pre-hashed form is accepted.
pub fn verify_minisign(
    key: &str,
    data: &mut dyn std::io::Read,
    signature: &str,
    kind: &str,
    version: &str,
) -> Result<()> {
    let key =
        minisign_verify::PublicKey::decode(key).map_err(|_| signature_error("kein Schlüssel im Programm"))?;
    let sig = minisign_verify::Signature::decode(signature).map_err(|_| signature_error("unlesbar"))?;
    // Fails for another key and for the old, not pre-hashed form.
    let mut verifier =
        key.verify_stream(&sig).map_err(|_| signature_error("sie stammt nicht vom Herausgeber"))?;
    let mut buf = vec![0u8; 1 << 16];
    let mut total = 0u64;
    loop {
        let n = data.read(&mut buf).map_err(|e| Error::Invalid(format!("Update nicht lesbar: {e}")))?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > MAX_PACKAGE {
            return Err(signature_error("Datei zu groß"));
        }
        verifier.update(&buf[..n]);
    }
    verifier
        .finalize()
        .map_err(|_| signature_error("die Datei wurde verändert oder stammt nicht vom Herausgeber"))?;
    // The trusted comment is covered by the signature too.
    if sig.trusted_comment().trim() != format!("{kind} {version}") {
        return Err(signature_error("sie gehört zu einer anderen Datei oder Version"));
    }
    Ok(())
}

/// [`verify_minisign`] with the key built into this program.
pub fn verify_package(data: &mut dyn std::io::Read, signature: &str, version: &str) -> Result<()> {
    verify_minisign(UPDATE_KEY, data, signature, package_kind(), version)
}

// ---------------------------------------------------------------------------
// Signatures of versions up to 1.4 (only made, no longer accepted)
//
// Installed versions up to 1.4 only install packages with this signature, so
// the release 1.5.0 carries it next to the minisign signature
// (scripts/sign_release.rs). A ".sig" file says (text, one item per line):
//
//     versolopdf-signature-v1
//     file: VersoloPDF-1.4.0-windows-x64.zip
//     sha256: <64 hex digits>
//     signature: <128 hex digits: ECDSA P-256 r‖s over SIGNED_PREFIX + file + "\n" + sha256 + "\n">
//
// The file name is signed too, so an older (also signed) version cannot be
// passed off as a newer one, and a Windows package not as a Mac one.

/// Public keys whose signatures are accepted (SEC1, uncompressed, hex). A
/// second key can be added before the first one is retired.
pub const UPDATE_KEYS: &[&str] = &[
    // Created 2026-11-10; the private key is kept by the developer.
    "04add7026fa7c4ca6b96cff63700c8c781ac0f7383bd15799272925734bcb780c2691bfb43399b14d3dd1b2cfaea1f53be034ba2b1f924853c13776d6a9916e38c",
];

const SIGNATURE_HEADER: &str = "versolopdf-signature-v1";
const SIGNED_PREFIX: &str = "versolopdf-update-v1\n";

/// The text that is signed for `file` with checksum `sha256` (lower-case hex).
pub fn signed_message(file: &str, sha256: &str) -> String {
    format!("{SIGNED_PREFIX}{file}\n{sha256}\n")
}

/// The content of a ".sig" file.
pub fn signature_file(file: &str, sha256: &str, signature: &[u8]) -> String {
    let hex: String = signature.iter().map(|b| format!("{b:02x}")).collect();
    format!("{SIGNATURE_HEADER}\nfile: {file}\nsha256: {sha256}\nsignature: {hex}\n")
}

fn from_hex(hex: &str) -> Option<Vec<u8>> {
    let hex = hex.trim();
    if !hex.len().is_multiple_of(2) {
        return None;
    }
    (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok()).collect()
}

/// Checks a ".sig" file against the package name `file` with the keys
/// `keys`; returns the signed SHA-256 checksum (lower-case hex).
pub fn verify_signature(text: &str, file: &str, keys: &[&str]) -> Result<String> {
    use p256::ecdsa::signature::Verifier;
    let bad = |why: &str| Error::Invalid(format!("Update-Signatur ungültig: {why}"));
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    if lines.next() != Some(SIGNATURE_HEADER) {
        return Err(bad("unbekanntes Format"));
    }
    let mut value = |key: &str| -> Result<String> {
        lines
            .next()
            .and_then(|l| l.strip_prefix(key))
            .map(|v| v.trim().to_string())
            .ok_or_else(|| bad("unvollständig"))
    };
    let signed_file = value("file:")?;
    let sha256 = value("sha256:")?.to_ascii_lowercase();
    let signature = value("signature:")?;
    if signed_file != file {
        return Err(bad("sie gehört zu einer anderen Datei"));
    }
    if !is_sha256_hex(&sha256) {
        return Err(bad("Prüfsumme fehlt"));
    }
    let signature = from_hex(&signature)
        .and_then(|b| p256::ecdsa::Signature::from_slice(&b).ok())
        .ok_or_else(|| bad("Unterschrift unlesbar"))?;
    let message = signed_message(&signed_file, &sha256);
    let trusted = keys.iter().filter_map(|k| from_hex(k)).any(|k| {
        p256::ecdsa::VerifyingKey::from_sec1_bytes(&k)
            .is_ok_and(|key| key.verify(message.as_bytes(), &signature).is_ok())
    });
    if !trusted {
        return Err(bad("sie stammt nicht vom Herausgeber von VersoloPDF"));
    }
    Ok(sha256)
}

/// Signs a package (used by the release script `examples/sign_release.rs`):
/// returns the content of its ".sig" file. `secret` is the 32-byte private
/// key.
pub fn sign_package(secret: &[u8], file: &str, sha256: &str) -> Result<String> {
    use p256::ecdsa::signature::Signer;
    let key =
        p256::ecdsa::SigningKey::from_slice(secret).map_err(|_| Error::Invalid("invalid key".into()))?;
    let signature: p256::ecdsa::Signature = key.sign(signed_message(file, sha256).as_bytes());
    Ok(signature_file(file, sha256, &signature.to_bytes()))
}

/// The public key (SEC1 uncompressed hex) of a private key.
pub fn public_key_hex(secret: &[u8]) -> Result<String> {
    let key =
        p256::ecdsa::SigningKey::from_slice(secret).map_err(|_| Error::Invalid("invalid key".into()))?;
    Ok(key.verifying_key().to_sec1_point(false).as_bytes().iter().map(|b| format!("{b:02x}")).collect())
}

/// The SHA-256 checksum of a file (lower-case hex).
pub fn file_sha256(path: &Path) -> Result<String> {
    sha256_file(path)
}

/// The running version.
pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// "v1.2.3" / "1.2" / "1.2.3-beta" as numbers (pre-release text ignored).
pub fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let text = text.trim().trim_start_matches(['v', 'V']);
    let core = text.split(['-', '+', ' ']).next()?;
    let mut parts = core.split('.').map(|p| p.parse::<u64>().ok());
    let major = parts.next()??;
    let minor = parts.next().unwrap_or(Some(0))?;
    let patch = parts.next().unwrap_or(Some(0))?;
    Some((major, minor, patch))
}

/// True if `candidate` is a higher version than `current`. The candidate
/// must be a plain "x.y.z" (no pre-release).
pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (strict_version(candidate), parse_version(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// "1.2.3" (or "v1.2.3") only: three numbers, nothing else.
pub fn strict_version(text: &str) -> Option<(u64, u64, u64)> {
    let text = text.trim();
    let text = text.strip_prefix('v').unwrap_or(text);
    let mut parts = text.split('.');
    let mut number = || -> Option<u64> {
        let p = parts.next()?;
        if p.is_empty() || p.len() > 6 || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        p.parse().ok()
    };
    let version = (number()?, number()?, number()?);
    parts.next().is_none().then_some(version)
}

// ---------------------------------------------------------------------------
// A small JSON reader (enough for the GitHub answer; no extra library).

#[derive(Debug, Clone, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(items) => items.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn str(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
}

struct Reader<'a> {
    s: &'a [u8],
    i: usize,
}

const MAX_DEPTH: usize = 64;

impl Reader<'_> {
    fn ws(&mut self) {
        while self.s.get(self.i).is_some_and(|c| matches!(c, b' ' | b'\t' | b'\n' | b'\r')) {
            self.i += 1;
        }
    }

    fn eat(&mut self, c: u8) -> Option<()> {
        self.ws();
        (self.s.get(self.i) == Some(&c)).then(|| self.i += 1)
    }

    fn word(&mut self, w: &[u8], v: Json) -> Option<Json> {
        self.s[self.i..].starts_with(w).then(|| {
            self.i += w.len();
            v
        })
    }

    fn value(&mut self, depth: usize) -> Option<Json> {
        if depth > MAX_DEPTH {
            return None;
        }
        self.ws();
        match *self.s.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut items = Vec::new();
                if self.eat(b'}').is_some() {
                    return Some(Json::Obj(items));
                }
                loop {
                    self.ws();
                    let key = self.string()?;
                    self.eat(b':')?;
                    items.push((key, self.value(depth + 1)?));
                    if self.eat(b',').is_none() {
                        self.eat(b'}')?;
                        return Some(Json::Obj(items));
                    }
                }
            }
            b'[' => {
                self.i += 1;
                let mut items = Vec::new();
                if self.eat(b']').is_some() {
                    return Some(Json::Arr(items));
                }
                loop {
                    items.push(self.value(depth + 1)?);
                    if self.eat(b',').is_none() {
                        self.eat(b']')?;
                        return Some(Json::Arr(items));
                    }
                }
            }
            b'"' => self.string().map(Json::Str),
            b't' => self.word(b"true", Json::Bool(true)),
            b'f' => self.word(b"false", Json::Bool(false)),
            b'n' => self.word(b"null", Json::Null),
            _ => {
                let start = self.i;
                while self
                    .s
                    .get(self.i)
                    .is_some_and(|c| matches!(c, b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'))
                {
                    self.i += 1;
                }
                std::str::from_utf8(&self.s[start..self.i]).ok()?.parse().ok().map(Json::Num)
            }
        }
    }

    fn hex4(&mut self) -> Option<u32> {
        let h = self.s.get(self.i..self.i + 4)?;
        self.i += 4;
        u32::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok()
    }

    fn string(&mut self) -> Option<String> {
        if self.s.get(self.i) != Some(&b'"') {
            return None;
        }
        self.i += 1;
        let mut out = Vec::new();
        loop {
            let c = *self.s.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => return String::from_utf8(out).ok(),
                b'\\' => {
                    let e = *self.s.get(self.i)?;
                    self.i += 1;
                    let ch = match e {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => {
                            let mut code = self.hex4()?;
                            // A surrogate pair.
                            if (0xD800..0xDC00).contains(&code) && self.s[self.i..].starts_with(b"\\u") {
                                self.i += 2;
                                let low = self.hex4()?;
                                code = 0x10000 + ((code - 0xD800) << 10) + (low.checked_sub(0xDC00)? & 0x3FF);
                            }
                            char::from_u32(code).unwrap_or('\u{FFFD}')
                        }
                        _ => return None,
                    };
                    let mut buf = [0u8; 4];
                    out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                }
                _ => out.push(c),
            }
        }
    }
}

fn parse_json(text: &str) -> Option<Json> {
    let mut r = Reader { s: text.as_bytes(), i: 0 };
    let v = r.value(0)?;
    r.ws();
    (r.i == r.s.len()).then_some(v)
}

/// Reads GitHub's answer for "the latest release".
pub fn parse_release(text: &str) -> Result<Release> {
    let bad = || Error::Invalid("unexpected answer from GitHub".into());
    let json = parse_json(text).ok_or_else(bad)?;
    let tag = json.str("tag_name").ok_or_else(bad)?;
    let version = tag.trim().trim_start_matches('v').to_string();
    if strict_version(&version).is_none() {
        return Err(bad());
    }
    // Drafts and test versions are never installed.
    let flag = |key: &str| matches!(json.get(key), Some(Json::Bool(true)));
    if flag("draft") || flag("prerelease") {
        return Err(Error::Invalid("the latest release is not a final version".into()));
    }
    let mut release = Release {
        version,
        notes: json.str("body").unwrap_or_default().chars().take(20_000).collect(),
        page: json.str("html_url").unwrap_or_default().to_string(),
        windows: None,
        windows_sha: None,
        windows_minisig: None,
        macos: None,
        macos_sha: None,
        macos_sig: None,
        macos_minisig: None,
    };
    if let Some(Json::Arr(assets)) = json.get("assets") {
        for a in assets {
            let (Some(name), Some(url)) = (a.str("name"), a.str("browser_download_url")) else { continue };
            if !is_release_url(url) {
                continue;
            }
            let size = match a.get("size") {
                Some(Json::Num(n)) if *n >= 0.0 => *n as u64,
                _ => 0,
            };
            let sha256 = a
                .str("digest")
                .and_then(|d| d.strip_prefix("sha256:"))
                .map(str::to_ascii_lowercase)
                .filter(|h| is_sha256_hex(h));
            let asset = Asset { name: name.to_string(), url: url.to_string(), size, sha256 };
            // Only the packages of exactly this version.
            let windows = format!("VersoloPDF-{}-windows-x64-setup.exe", release.version);
            let macos = format!("VersoloPDF-{}-macos.zip", release.version);
            let slot = match name.strip_prefix(windows.as_str()) {
                Some("") => &mut release.windows,
                Some(".sha256") => &mut release.windows_sha,
                Some(".minisig") => &mut release.windows_minisig,
                _ => match name.strip_prefix(macos.as_str()) {
                    Some("") => &mut release.macos,
                    Some(".sha256") => &mut release.macos_sha,
                    Some(".sig") => &mut release.macos_sig,
                    Some(".minisig") => &mut release.macos_minisig,
                    _ => continue,
                },
            };
            *slot = Some(asset);
        }
    }
    Ok(release)
}

/// Only files of this project's releases on GitHub are downloaded.
fn is_release_url(url: &str) -> bool {
    let prefix = format!("https://github.com/{REPOSITORY}/releases/download/");
    url.starts_with(&prefix)
        && !url.chars().any(|c| c.is_control() || c.is_whitespace())
        && !url.contains("..")
        && !url[prefix.len()..].contains(['?', '#', '\\', '@', '%'])
}

fn is_sha256_hex(h: &str) -> bool {
    h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())
}

// ---------------------------------------------------------------------------
// Network

#[cfg(not(windows))]
fn curl() -> Command {
    let mut cmd = Command::new("curl");
    cmd.args(["--silent", "--show-error", "--location"])
        .args(["--proto", "=https", "--proto-redir", "=https"])
        .args(["--tlsv1.2", "--max-redirs", "10", "--connect-timeout", "20"])
        .args(["--user-agent", "VersoloPDF-update-check"]);
    cmd
}

#[cfg(not(windows))]
fn curl_error(output: &std::process::Output) -> Error {
    let message = String::from_utf8_lossy(&output.stderr).trim().chars().take(400).collect::<String>();
    Error::Invalid(if message.is_empty() { "download failed".into() } else { message })
}

/// The HTTP status and the text GitHub answers with.
#[cfg(windows)]
fn ask(url: &str) -> Result<(String, String)> {
    let mut body = Vec::new();
    let limit = std::time::Duration::from_secs(30);
    let status =
        crate::winhttp::get(url, "Accept: application/vnd.github+json", MAX_ANSWER as u64, limit, &mut body)?;
    Ok((status.to_string(), String::from_utf8_lossy(&body).into_owned()))
}

#[cfg(not(windows))]
fn ask(url: &str) -> Result<(String, String)> {
    let output = curl()
        .args(["--max-time", "30", "--header", "Accept: application/vnd.github+json"])
        .args(["--write-out", "\n%{http_code}"])
        .arg(url)
        .output()
        .map_err(|e| Error::Invalid(format!("curl: {e}")))?;
    if !output.status.success() {
        return Err(curl_error(&output));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let (body, code) = text.rsplit_once('\n').unwrap_or(("", text.as_ref()));
    Ok((code.trim().to_string(), body.to_string()))
}

/// Asks GitHub for the latest release. `Ok(None)`: the project has no
/// (public) release yet.
pub fn fetch_latest() -> Result<Option<Release>> {
    let (code, body) = ask(&format!("https://api.github.com/repos/{REPOSITORY}/releases/latest"))?;
    match code.as_str() {
        "200" if body.len() <= MAX_ANSWER => parse_release(&body).map(Some),
        "404" => Ok(None),
        other => Err(Error::Invalid(format!("GitHub: HTTP {other}"))),
    }
}

fn sha256_file(path: &Path) -> Result<String> {
    use sha2::Digest;
    let mut file = std::fs::File::open(path).map_err(|e| Error::io(path, e))?;
    let mut hasher = sha2::Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = std::io::Read::read(&mut file, &mut buf).map_err(|e| Error::io(path, e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(windows)]
fn download(asset: &Asset, dest: &Path, max: u64) -> Result<()> {
    let mut file = std::fs::File::create(dest).map_err(|e| Error::io(dest, e))?;
    let limit = std::time::Duration::from_secs(1800);
    let result = match crate::winhttp::get(&asset.url, "", max, limit, &mut file) {
        Ok(200) => Ok(()),
        Ok(status) => Err(Error::Invalid(format!("GitHub: HTTP {status}"))),
        Err(e) => Err(e),
    };
    drop(file);
    if result.is_err() {
        std::fs::remove_file(dest).ok();
    }
    result
}

#[cfg(not(windows))]
fn download(asset: &Asset, dest: &Path, max: u64) -> Result<()> {
    let output = curl()
        .args(["--fail", "--max-time", "1800", "--max-filesize", &max.to_string()])
        .arg("--output")
        .arg(dest)
        .arg(&asset.url)
        .output()
        .map_err(|e| Error::Invalid(format!("curl: {e}")))?;
    if !output.status.success() {
        std::fs::remove_file(dest).ok();
        return Err(curl_error(&output));
    }
    Ok(())
}

/// Shown when a release carries no signature.
pub const UNSIGNED: &str = "Dieses Update ist nicht signiert und wird deshalb nicht installiert. Bitte etwas später erneut versuchen oder die neue Version selbst von der Projektseite laden.";

/// The private folder for downloaded updates of this user
/// (`%LOCALAPPDATA%\VersoloPDF\updates`, `~/Library/Caches/VersoloPDF/updates`).
pub fn updates_dir() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Caches/VersoloPDF/updates"))
    } else if cfg!(windows) {
        crate::files::data_dir().map(|d| d.join("updates"))
    } else {
        None
    }
}

/// A downloaded package (Windows: installer, macOS: zip), checked, and its
/// minisign signature file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Downloaded {
    pub package: PathBuf,
    pub signature: PathBuf,
    pub version: String,
}

/// Downloads the package of `release` for this system and its minisign
/// signature into `dir`, and checks the signature. Nothing unsigned or
/// not matching is kept.
pub fn download_package(release: &Release, dir: &Path) -> Result<Downloaded> {
    if !key_configured() {
        return Err(Error::Invalid("this program has no update key".into()));
    }
    let (asset, _) =
        package_of(release).ok_or_else(|| Error::Invalid("no package for this system".into()))?;
    let sig_asset = signature_of(release).ok_or_else(|| Error::Invalid(UNSIGNED.into()))?;
    if !is_newer(&release.version, current_version()) {
        return Err(Error::Invalid("this version is not newer than the installed one".into()));
    }
    if asset.size > MAX_PACKAGE {
        return Err(Error::Invalid("the package is too large".into()));
    }
    std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    let package = dir.join(&asset.name);
    let signature = dir.join(format!("{}.minisig", asset.name));
    download(sig_asset, &signature, MAX_SIGNATURE)?;
    download(asset, &package, MAX_PACKAGE)?;
    // Checked here already, so a broken download is reported at once; the
    // installing program checks again.
    let checked = (|| {
        let text = std::fs::read_to_string(&signature).map_err(|e| Error::io(&signature, e))?;
        let mut file = std::fs::File::open(&package).map_err(|e| Error::io(&package, e))?;
        verify_package(&mut file, &text, &release.version)
    })();
    if let Err(err) = checked {
        std::fs::remove_file(&package).ok();
        std::fs::remove_file(&signature).ok();
        return Err(err);
    }
    Ok(Downloaded { package, signature, version: release.version.clone() })
}

/// Removes downloaded packages of this or older versions (at start).
pub fn clean_old_downloads() {
    let Some(dir) = updates_dir() else { return };
    let Ok(entries) = std::fs::read_dir(&dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let version = name.strip_prefix("VersoloPDF-").and_then(|n| n.split('-').next()).unwrap_or("");
        if !is_newer(version, current_version()) {
            let path = entry.path();
            if path.is_dir() {
                std::fs::remove_dir_all(&path).ok()
            } else {
                std::fs::remove_file(&path).ok()
            };
        }
    }
}

/// True if new files can be written into `dir`.
pub fn folder_writable(dir: &Path) -> bool {
    let probe = dir.join(".versolopdf-update-probe");
    let ok = std::fs::write(&probe, b"x").is_ok();
    std::fs::remove_file(&probe).ok();
    ok
}

/// Name of the program bundle on macOS.
pub const MAC_APP: &str = "VersoloPDF.app";

/// Where an update is installed: on Windows the program folder, on macOS
/// the program bundle ("…/VersoloPDF.app"). None when the program does not
/// run from such a place (e.g. a development build or an unpacked package).
pub fn install_target() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    if cfg!(target_os = "macos") {
        // …/VersoloPDF.app/Contents/MacOS/VersoloPDF
        let bundle = exe.parent()?.parent()?.parent()?;
        if bundle.extension().is_none_or(|e| e != "app") {
            return None;
        }
        // Started from macOS' hidden read-only copy: install where the
        // user put the app.
        #[cfg(target_os = "macos")]
        if let Some(original) = crate::macos::original_bundle_path(bundle) {
            return Some(original);
        }
        Some(bundle.to_path_buf())
    } else if cfg!(windows) {
        // Only a copy the installer made; an unpacked package is replaced
        // by the user.
        exe.parent().filter(|d| d.join(UNINSTALLER).is_file()).map(PathBuf::from)
    } else {
        None
    }
}

/// The uninstaller Inno Setup puts into the program folder.
pub const UNINSTALLER: &str = "unins000.exe";

/// The program file inside an installation (`install_target`) or an
/// unpacked package.
pub fn program_exe(dir: &Path) -> PathBuf {
    if cfg!(target_os = "macos") { dir.join("Contents/MacOS/VersoloPDF") } else { dir.join("VersoloPDF.exe") }
}

/// The folder that has to be writable to install into `target`.
pub fn install_folder(target: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        target.parent().unwrap_or(target).to_path_buf()
    } else {
        target.to_path_buf()
    }
}

/// The bundle `VersoloPDF.app` in `dir` (or one folder below).
#[cfg(not(windows))]
fn mac_bundle(dir: &Path) -> Option<PathBuf> {
    let direct = dir.join(MAC_APP);
    if program_exe(&direct).is_file() {
        return Some(direct);
    }
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path().join(MAC_APP)).find(|p| program_exe(p).is_file())
}

/// Unpacks the macOS package into the new, empty folder `work`; returns the
/// new bundle.
#[cfg(not(windows))]
pub fn unpack(zip: &Path, work: &Path) -> Result<PathBuf> {
    // ditto keeps the bundle intact (permissions, signature).
    let output = Command::new("/usr/bin/ditto")
        .args(["-x", "-k"])
        .arg(zip)
        .arg(work)
        .output()
        .map_err(|e| Error::Invalid(format!("ditto: {e}")))?;
    if !output.status.success() {
        return Err(curl_error(&output));
    }
    mac_bundle(work).ok_or_else(|| Error::Invalid(format!("{MAC_APP} not found in the package")))
}

/// macOS: argument with which the installed program installs an update:
/// `--install-update <target> <zip> <minisig> <version>`. (Versions up to
/// 1.4 start the *new* program with only `<target>`; see [`install_main`].)
pub const INSTALL_ARG: &str = "--install-update";
/// Argument with which the new version waits until the old one has closed
/// (followed by its process id).
pub const WAIT_ARG: &str = "--after-update";

/// Waits until the process `pid` has ended, at most `seconds`. Returns
/// false if it still runs.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn wait_for_exit(pid: u32, seconds: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
    // SAFETY: plain calls; the handle is checked and closed once.
    unsafe {
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if handle.is_null() {
            return true; // already gone
        }
        let done = WaitForSingleObject(handle, seconds.saturating_mul(1000)) == WAIT_OBJECT_0;
        CloseHandle(handle);
        done
    }
}

#[cfg(unix)]
#[allow(unsafe_code)]
pub fn wait_for_exit(pid: u32, seconds: u32) -> bool {
    let Ok(pid) = libc::pid_t::try_from(pid) else { return true };
    // SAFETY: signal 0 only asks whether the process exists.
    let alive = || unsafe { libc::kill(pid, 0) } == 0;
    for _ in 0..seconds * 10 {
        if !alive() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    !alive()
}

/// Replaces the bundle `target` by a copy of the bundle `source` (macOS).
/// The new bundle is copied next to the old one first; the old one is only
/// removed once the new one is in place (a running program keeps working,
/// its files stay open). Returns the number of files.
pub fn install_bundle(source: &Path, target: &Path) -> Result<usize> {
    if !program_exe(source).is_file() {
        return Err(Error::Invalid("no program in the new bundle".into()));
    }
    let folder = target.parent().ok_or_else(|| Error::Invalid("no folder".into()))?;
    let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| MAC_APP.into());
    let fresh = folder.join(format!(".{name}.new"));
    let old = folder.join(format!(".{name}.old"));
    std::fs::remove_dir_all(&fresh).ok();
    std::fs::remove_dir_all(&old).ok();
    copy_tree(source, &fresh, 0).map_err(|e| {
        std::fs::remove_dir_all(&fresh).ok();
        Error::io(&fresh, e)
    })?;
    let mut files = Vec::new();
    files_below(&fresh, Path::new(""), 8, &mut files).map_err(|e| Error::io(&fresh, e))?;
    let had_old = target.exists();
    if had_old && let Err(e) = std::fs::rename(target, &old) {
        std::fs::remove_dir_all(&fresh).ok();
        return Err(Error::io(target, e));
    }
    if let Err(e) = std::fs::rename(&fresh, target) {
        // Back to the old version.
        if had_old {
            std::fs::rename(&old, target).ok();
        }
        std::fs::remove_dir_all(&fresh).ok();
        return Err(Error::io(target, e));
    }
    std::fs::remove_dir_all(&old).ok();
    Ok(files.len())
}

/// Copies a folder with its files, links and permissions.
fn copy_tree(from: &Path, to: &Path, depth: usize) -> std::io::Result<()> {
    if depth > 12 {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    std::fs::create_dir_all(to)?;
    std::fs::set_permissions(to, std::fs::metadata(from)?.permissions())?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let (src, dest) = (entry.path(), to.join(entry.file_name()));
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            #[cfg(unix)]
            std::os::unix::fs::symlink(std::fs::read_link(&src)?, &dest)?;
        } else if kind.is_dir() {
            copy_tree(&src, &dest, depth + 1)?;
        } else {
            // std::fs::copy keeps the permissions (the program stays executable).
            std::fs::copy(&src, &dest)?;
        }
    }
    Ok(())
}

/// All files below `dir` (relative paths), at most a few folders deep.
fn files_below(dir: &Path, rel: &Path, depth: usize, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir.join(rel))? {
        let entry = entry?;
        let path = rel.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            if depth > 0 {
                files_below(dir, &path, depth - 1, out)?;
            }
        } else {
            out.push(path);
        }
    }
    Ok(())
}

/// Shown when macOS runs VersoloPDF from a hidden read-only copy and its
/// real place is unknown.
pub const TRANSLOCATED: &str = "macOS startet VersoloPDF aus einer schreibgeschützten Kopie, weil das Programm noch nicht mit dem Finder verschoben wurde. Bitte VersoloPDF beenden, VersoloPDF.app im Finder in den Ordner „Programme“ ziehen, von dort starten und das Update erneut versuchen.";

/// Arguments for the Windows installer: for whom the program is installed is
/// kept, and questions answered at the first installation are left out (see
/// packaging/windows/VersoloPDF.iss).
pub fn setup_args(for_all_users: bool) -> [&'static str; 3] {
    ["/UPDATE=1", "/NORESTART", if for_all_users { "/ALLUSERS" } else { "/CURRENTUSER" }]
}

/// Checks the downloaded installer once more and starts it, visible for the
/// user. VersoloPDF then closes.
#[cfg(windows)]
pub fn run_installer(update: &Downloaded, target: &Path) -> Result<()> {
    if crate::mail::no_external() {
        return Err(Error::Invalid("Testbetrieb: keine Installation".into()));
    }
    if !is_newer(&update.version, current_version()) {
        return Err(Error::Invalid(format!("{} is not newer than {}", update.version, current_version())));
    }
    let text = std::fs::read_to_string(&update.signature).map_err(|e| Error::io(&update.signature, e))?;
    let mut package = open_locked(&update.package)?;
    verify_package(&mut package, &text, &update.version)?;
    start_setup(package, &update.package, &setup_args(!folder_writable(target)))?;
    log::info!("Installer der Version {} gestartet", update.version);
    Ok(())
}

/// Starts the installer at `path`, whose locked and checked file is `file`.
/// The installer inherits the lock, so nobody can change the file as long as
/// it runs (also while Windows asks for administrator rights).
#[cfg(windows)]
#[allow(unsafe_code)]
fn start_setup(file: std::fs::File, path: &Path, args: &[&str]) -> Result<std::process::Child> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
    // SAFETY: an open file handle owned by `file`.
    if unsafe { SetHandleInformation(file.as_raw_handle(), HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) } == 0 {
        return Err(Error::io(path, std::io::Error::last_os_error()));
    }
    std::process::Command::new(path).args(args).spawn().map_err(|e| Error::io(path, e))
}

/// Lets the *installed* program (the running one) install the downloaded
/// update into `target` and waits until it is done. A write-protected folder
/// (e.g. under "Programme") makes the system ask for administrator rights
/// first. The downloaded program itself is never started here.
#[cfg(not(windows))]
pub fn run_installer(update: &Downloaded, target: &Path) -> Result<()> {
    if crate::mail::no_external() {
        return Err(Error::Invalid("Testbetrieb: keine Installation".into()));
    }
    if target.to_string_lossy().contains("/AppTranslocation/") {
        return Err(Error::Invalid(TRANSLOCATED.into()));
    }
    let installed =
        std::env::current_exe().map_err(|e| Error::Invalid(format!("program file unknown: {e}")))?;
    let args: Vec<std::ffi::OsString> = vec![
        INSTALL_ARG.into(),
        target.into(),
        update.package.clone().into(),
        update.signature.clone().into(),
        update.version.clone().into(),
    ];
    log::info!("Update {} wird installiert", update.version);
    let code = if folder_writable(&install_folder(target)) {
        let mut cmd = Command::new(&installed);
        cmd.args(&args);
        cmd.status().map_err(|e| Error::Invalid(format!("{}: {e}", installed.display())))?.code().unwrap_or(1)
            as u32
    } else {
        elevated(&installed, &args)?
    };
    if code == 0 {
        Ok(())
    } else {
        Err(Error::Invalid(
            "Die neue Version konnte nicht installiert werden (Details im Fehlerprotokoll).".into(),
        ))
    }
}

/// Runs the installed program as administrator: macOS asks for an
/// administrator's password. The paths are passed as arguments, never as
/// script text.
#[cfg(target_os = "macos")]
fn elevated(installed: &Path, args: &[std::ffi::OsString]) -> Result<u32> {
    let output = Command::new("/usr/bin/osascript")
        .args(["-e", "on run argv"])
        .args([
            "-e",
            "set cmd to quoted form of item 1 of argv",
            "-e",
            "repeat with i from 2 to count of argv",
            "-e",
            "set cmd to cmd & \" \" & quoted form of item i of argv",
            "-e",
            "end repeat",
            "-e",
            "do shell script cmd with administrator privileges",
        ])
        .args(["-e", "end run"])
        .arg(installed)
        .args(args)
        .output()
        .map_err(|e| Error::Invalid(format!("osascript: {e}")))?;
    if output.status.success() {
        return Ok(0);
    }
    let text = String::from_utf8_lossy(&output.stderr);
    // -128: the user cancelled the password question.
    if text.contains("-128") {
        return Err(Error::Invalid("Die Installation wurde abgebrochen (keine Administratorrechte).".into()));
    }
    Ok(1)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn elevated(_installed: &Path, _args: &[std::ffi::OsString]) -> Result<u32> {
    Err(Error::Invalid("Der Programmordner ist schreibgeschützt.".into()))
}

/// Opens the downloaded package so that nobody can change, replace or
/// delete it while it is used (Windows: others may only read it).
fn open_locked(path: &Path) -> Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        options.share_mode(FILE_SHARE_READ);
    }
    options.open(path).map_err(|e| Error::io(path, e))
}

/// The folder an update is unpacked into before it replaces the program:
/// next to the bundle, so it has the same protection.
#[cfg(not(windows))]
fn work_folder(target: &Path) -> Result<PathBuf> {
    let parent = target.parent().ok_or_else(|| Error::Invalid("no folder".into()))?;
    let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(parent.join(format!(".{name}.update")))
}

/// What `--install-update` does, in the installed program (macOS, possibly
/// with administrator rights): check the downloaded package once more with
/// the key built into *this* program, unpack it into a folder only this
/// program may write to, and replace the bundle. Returns the exit code.
/// On Windows the installer does this work; the argument does nothing.
pub fn install_main(args: &[std::ffi::OsString]) -> i32 {
    #[cfg(windows)]
    let result: Result<usize> = {
        let _ = args;
        Err(Error::Invalid("updates are installed by the installer".into()))
    };
    #[cfg(not(windows))]
    let result = match args {
        // Versions up to 1.4 start the new program: it copies its own files.
        [target] => legacy_install(Path::new(target)),
        [target, zip, signature, version] => install_update(
            Path::new(target),
            Path::new(zip),
            Path::new(signature),
            &version.to_string_lossy(),
        ),
        _ => Err(Error::Invalid("wrong arguments".into())),
    };
    match result {
        Ok(count) => {
            log::info!("Update installiert ({count} Dateien)");
            0
        }
        Err(err) => {
            log::error!("Update nicht installiert: {err}");
            1
        }
    }
}

#[cfg(not(windows))]
fn legacy_install(target: &Path) -> Result<usize> {
    let exe = std::env::current_exe().map_err(|e| Error::Invalid(e.to_string()))?;
    let bundle = exe.ancestors().nth(3).map(PathBuf::from).unwrap_or_default();
    install_bundle(&bundle, target)
}

/// See [`install_main`].
#[cfg(not(windows))]
pub fn install_update(target: &Path, zip: &Path, signature: &Path, version: &str) -> Result<usize> {
    if !is_newer(version, current_version()) {
        return Err(Error::Invalid(format!("{version} is not newer than {}", current_version())));
    }
    // The program may only replace itself.
    let own = install_target().ok_or_else(|| Error::Invalid("program folder unknown".into()))?;
    let same = |a: &Path, b: &Path| match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if !same(&own, target) {
        return Err(Error::Invalid(format!("{} is not this program's folder", target.display())));
    }
    let mut sig_file = open_locked(signature)?;
    let mut text = String::new();
    std::io::Read::read_to_string(&mut std::io::Read::take(&mut sig_file, MAX_SIGNATURE), &mut text)
        .map_err(|e| Error::io(signature, e))?;
    // Held open (only readable for others) until the files are unpacked.
    let mut package = open_locked(zip)?;
    verify_package(&mut package, &text, version)?;
    let work = work_folder(target)?;
    std::fs::remove_dir_all(&work).ok();
    // A fresh folder made by this program; if something else made one in
    // between, stop.
    std::fs::create_dir(&work).map_err(|e| Error::io(&work, e))?;
    let result = (|| {
        let unpacked = unpack(zip, &work)?;
        drop(package);
        install_bundle(&unpacked, target)
    })();
    std::fs::remove_dir_all(&work).ok();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_compared() {
        assert_eq!(parse_version("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_version("0.2"), Some((0, 2, 0)));
        assert_eq!(parse_version("1.0.0-beta.1"), Some((1, 0, 0)));
        assert_eq!(parse_version("neu"), None);
        assert!(is_newer("v0.2.0", "0.1.0"));
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
        assert!(!is_newer("kaputt", "0.1.0"));
    }

    #[test]
    fn release_answer_is_read() {
        let json = r#"{
            "tag_name": "v0.2.0", "html_url": "https://github.com/MrMarkus42/VersoloPDF/releases/tag/v0.2.0",
            "body": "Neu: \u00c4nderungen \ud83d\ude00\nZeile 2", "draft": false, "id": 12,
            "assets": [
              {"name": "VersoloPDF-0.2.0-windows-x64-setup.exe", "size": 12345,
               "browser_download_url": "https://github.com/MrMarkus42/VersoloPDF/releases/download/v0.2.0/VersoloPDF-0.2.0-windows-x64-setup.exe",
               "digest": "sha256:ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef0123456789"},
              {"name": "VersoloPDF-0.2.0-windows-x64-setup.exe.sha256", "size": 99,
               "browser_download_url": "https://github.com/MrMarkus42/VersoloPDF/releases/download/v0.2.0/VersoloPDF-0.2.0-windows-x64-setup.exe.sha256",
               "digest": null},
              {"name": "evil-windows-x64-setup.exe", "size": 1,
               "browser_download_url": "https://example.org/evil-windows-x64-setup.exe"}
            ]
        }"#;
        let r = parse_release(json).unwrap();
        assert_eq!(r.version, "0.2.0");
        assert_eq!(r.notes, "Neu: Änderungen 😀\nZeile 2");
        let w = r.windows.unwrap();
        assert_eq!(w.size, 12345);
        assert_eq!(
            w.sha256.as_deref(),
            Some("abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789")
        );
        assert!(w.url.starts_with("https://github.com/MrMarkus42/VersoloPDF/releases/download/"));
        assert!(r.windows_sha.is_some());
        assert!(r.macos.is_none());
        let mac = json.replace("windows-x64-setup.exe", "macos.zip");
        let r = parse_release(&mac).unwrap();
        assert!(r.macos.is_some() && r.macos_sha.is_some() && r.windows.is_none());
        assert!(parse_release("{\"message\": \"Not Found\"}").is_err());
        assert!(parse_release("{\"tag_name\": ").is_err());
        assert!(parse_json(&"[".repeat(500)).is_none(), "deep nesting is refused");
    }

    #[cfg(unix)]
    #[test]
    fn bundle_is_replaced_as_a_whole() {
        use std::os::unix::fs::PermissionsExt;
        let base = std::env::temp_dir().join(format!("versolopdf-bundle-{}", std::process::id()));
        let (src, apps) = (base.join("neu").join(MAC_APP), base.join("Programme"));
        let target = apps.join(MAC_APP);
        for (dir, text) in [(&src, "neu"), (&target, "alt")] {
            let exe = program_exe(dir);
            std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
            std::fs::write(&exe, text).unwrap();
            std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        std::fs::write(target.join("alt-nur.txt"), b"weg").unwrap();
        std::os::unix::fs::symlink("Contents", src.join("Verweis")).unwrap();
        assert!(install_bundle(&src, &target).unwrap() >= 1);
        let exe = program_exe(&target);
        assert_eq!(std::fs::read(&exe).unwrap(), b"neu");
        assert_eq!(std::fs::metadata(&exe).unwrap().permissions().mode() & 0o111, 0o111, "stays executable");
        assert!(!target.join("alt-nur.txt").exists(), "the old bundle is gone");
        assert!(std::fs::symlink_metadata(target.join("Verweis")).unwrap().file_type().is_symlink());
        let left: Vec<_> = std::fs::read_dir(&apps).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left, vec![std::ffi::OsString::from(MAC_APP)], "no helper folders left");
        // Without a program in the new bundle nothing happens.
        assert!(install_bundle(&base.join("leer"), &target).is_err());
        assert_eq!(std::fs::read(&exe).unwrap(), b"neu");
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn signatures_are_checked() {
        let secret = [7u8; 32];
        let other = [9u8; 32];
        let public = public_key_hex(&secret).unwrap();
        let keys = [public.as_str()];
        let file = "VersoloPDF-9.9.9-windows-x64.zip";
        let sha = "ab".repeat(32);
        let sig = sign_package(&secret, file, &sha).unwrap();
        assert_eq!(verify_signature(&sig, file, &keys).unwrap(), sha);
        // Another file (older version, other system) is refused.
        assert!(verify_signature(&sig, "VersoloPDF-9.9.8-windows-x64.zip", &keys).is_err());
        assert!(verify_signature(&sig, "VersoloPDF-9.9.9-macos.zip", &keys).is_err());
        // A changed checksum or a foreign key is refused.
        let changed = sig.replace(&sha, &"cd".repeat(32));
        assert!(verify_signature(&changed, file, &keys).is_err());
        let foreign = sign_package(&other, file, &sha).unwrap();
        assert!(verify_signature(&foreign, file, &keys).is_err());
        // Broken files.
        assert!(verify_signature("", file, &keys).is_err());
        assert!(verify_signature(&sig.replace("signature: ", "signature: zz"), file, &keys).is_err());
        assert!(verify_signature(&sig, file, &[]).is_err());
        // A second key is accepted next to the first.
        let both = [public_key_hex(&other).unwrap(), public.clone()];
        let both: Vec<&str> = both.iter().map(String::as_str).collect();
        assert!(verify_signature(&sig, file, &both).is_ok());
    }

    #[test]
    fn the_built_in_key_is_valid() {
        assert!(!UPDATE_KEYS.is_empty());
        for key in UPDATE_KEYS {
            let bytes = from_hex(key).expect("hex");
            assert!(p256::ecdsa::VerifyingKey::from_sec1_bytes(&bytes).is_ok(), "{key}");
        }
    }

    #[test]
    fn signatures_are_found_in_the_release() {
        let base = "https://github.com/MrMarkus42/VersoloPDF/releases/download/v1.4.0/";
        let json = format!(
            r#"{{"tag_name": "v1.4.0", "assets": [
              {{"name": "VersoloPDF-1.4.0-windows-x64-setup.exe", "browser_download_url": "{base}VersoloPDF-1.4.0-windows-x64-setup.exe"}},
              {{"name": "VersoloPDF-1.4.0-macos.zip.sig", "browser_download_url": "{base}VersoloPDF-1.4.0-macos.zip.sig"}},
              {{"name": "VersoloPDF-1.4.0-windows-x64-setup.exe.minisig", "browser_download_url": "{base}VersoloPDF-1.4.0-windows-x64-setup.exe.minisig"}},
              {{"name": "VersoloPDF-1.4.0-macos.zip.minisig", "browser_download_url": "{base}VersoloPDF-1.4.0-macos.zip.minisig"}},
              {{"name": "VersoloPDF-1.3.0-windows-x64-setup.exe.minisig", "browser_download_url": "{base}VersoloPDF-1.3.0-windows-x64-setup.exe.minisig"}}
            ]}}"#
        );
        let r = parse_release(&json).unwrap();
        assert!(r.macos_sig.is_some());
        assert!(r.windows_minisig.as_ref().is_some_and(|a| a.name.starts_with("VersoloPDF-1.4.0-")));
        assert!(r.macos_minisig.is_some());
        // The package for running without installation is no update (and
        // older versions, which look for "….zip", are not offered one).
        let zip = json.replace("x64-setup.exe", "x64-portable.zip");
        assert!(parse_release(&zip).unwrap().windows.is_none());
        // Without a signature nothing is downloaded.
        let mut unsigned = r.clone();
        unsigned.windows_minisig = None;
        unsigned.macos_minisig = None;
        unsigned.version = "999.0.0".into();
        if package_of(&unsigned).is_some() && key_configured() {
            let err =
                download_package(&unsigned, &std::env::temp_dir().join("versolopdf-unsigned")).unwrap_err();
            assert!(err.to_string().contains("nicht signiert"), "{err}");
        }
    }

    #[test]
    fn drafts_test_versions_and_odd_tags_are_refused() {
        let json = |tag: &str, extra: &str| format!(r#"{{"tag_name": "{tag}", {extra} "assets": []}}"#);
        assert!(parse_release(&json("v2.0.0", "")).is_ok());
        assert!(parse_release(&json("v2.0.0", r#""draft": true,"#)).is_err());
        assert!(parse_release(&json("v2.0.0", r#""prerelease": true,"#)).is_err());
        for tag in ["v2.0", "2.0.0-beta", "2.0.0.1", "v2..0", "neu", "1234567.0.0"] {
            assert!(parse_release(&json(tag, "")).is_err(), "{tag}");
        }
        assert_eq!(strict_version("v1.10.0"), Some((1, 10, 0)));
        assert!(is_newer("1.10.0", "1.9.9"));
        assert!(!is_newer("1.10.0-rc1", "1.9.9"));
        assert!(!is_newer("1.4.0", "1.4.0"));
    }

    #[test]
    fn only_this_projects_release_files_are_fetched() {
        let ok =
            "https://github.com/MrMarkus42/VersoloPDF/releases/download/v1.5.0/VersoloPDF-1.5.0-macos.zip";
        assert!(is_release_url(ok));
        for bad in [
            "http://github.com/MrMarkus42/VersoloPDF/releases/download/v1.5.0/a.zip",
            "https://github.com/MrMarkus42/VersoloPDF/releases/download/../../x/a.zip",
            "https://github.com/MrMarkus42/VersoloPDF/releases/download/v1.5.0/a.zip?x=1",
            "https://github.com/MrMarkus42/VersoloPDF/releases/download/v1.5.0/a.zip#x",
            "https://github.com/MrMarkus42/VersoloPDF/releases/download/v1.5.0/@evil.org/a.zip",
            "https://github.com/MrMarkus42/VersoloPDF-evil/releases/download/v1.5.0/a.zip",
            "https://github.com/Other/VersoloPDF/releases/download/v1.5.0/a.zip",
            "https://evil.org/MrMarkus42/VersoloPDF/releases/download/v1.5.0/a.zip",
            "https://github.com/MrMarkus42/VersoloPDF/releases/download/v1.5.0/a b.zip",
        ] {
            assert!(!is_release_url(bad), "{bad}");
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn hidden_read_only_copy_is_not_written() {
        let hidden = Path::new("/private/var/folders/x/T/AppTranslocation/ABC/d/VersoloPDF.app");
        let update = Downloaded {
            package: PathBuf::from("/tmp/neu.zip"),
            signature: PathBuf::from("/tmp/neu.zip.minisig"),
            version: "99.0.0".into(),
        };
        let err = run_installer(&update, hidden).unwrap_err().to_string();
        // (in tests VERSOLOPDF_NO_EXTERNAL may stop it first)
        assert!(err.contains("Programme") || err.contains("Testbetrieb"), "{err}");
    }

    #[cfg(not(windows))]
    #[test]
    fn install_refuses_old_versions_and_other_folders() {
        let dir = tempfile::tempdir().unwrap();
        let (zip, sig) = (dir.path().join("p.zip"), dir.path().join("p.zip.minisig"));
        std::fs::write(&zip, b"PK").unwrap();
        std::fs::write(&sig, b"x").unwrap();
        // Not newer than this program.
        let err = install_update(dir.path(), &zip, &sig, current_version()).unwrap_err().to_string();
        assert!(err.contains("not newer"), "{err}");
        // Only the program's own folder (a test run has none, or another one).
        let err = install_update(dir.path(), &zip, &sig, "999.0.0").unwrap_err().to_string();
        assert!(err.contains("folder"), "{err}");
        // Wrong arguments.
        assert_eq!(install_main(&["a".into(), "b".into()]), 1);
    }

    #[test]
    fn the_installer_keeps_the_kind_of_installation() {
        assert_eq!(setup_args(true), ["/UPDATE=1", "/NORESTART", "/ALLUSERS"]);
        assert_eq!(setup_args(false), ["/UPDATE=1", "/NORESTART", "/CURRENTUSER"]);
        // Nothing hidden: the user sees the installer.
        assert!(!setup_args(true).iter().any(|a| a.contains("SILENT")));
    }

    #[cfg(windows)]
    #[test]
    fn a_locked_installer_cannot_be_changed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("setup.exe");
        std::fs::write(&path, b"x").unwrap();
        let locked = open_locked(&path).unwrap();
        assert!(std::fs::write(&path, b"y").is_err() && std::fs::remove_file(&path).is_err());
        drop(locked);
        std::fs::write(&path, b"y").unwrap();
    }

    /// Installs VersoloPDF for this user: only on GitHub's computers (see
    /// the Windows workflow), with the installer in VERSOLOPDF_TEST_SETUP.
    #[cfg(windows)]
    #[test]
    #[ignore = "installs the program"]
    fn the_installer_runs_while_it_is_locked() {
        assert!(std::env::var_os("GITHUB_ACTIONS").is_some(), "only on GitHub's computers");
        let path = PathBuf::from(std::env::var_os("VERSOLOPDF_TEST_SETUP").unwrap());
        let mut args = setup_args(false).to_vec();
        args.extend(["/VERYSILENT", "/SUPPRESSMSGBOXES"]);
        let mut child = start_setup(open_locked(&path).unwrap(), &path, &args).unwrap();
        assert!(std::fs::OpenOptions::new().write(true).open(&path).is_err(), "still locked");
        assert!(child.wait().unwrap().success());
    }

    // -----------------------------------------------------------------------
    // minisign signatures, with test keys made here in minisign's format.

    fn b64(data: &[u8]) -> String {
        const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut s = String::new();
        for c in data.chunks(3) {
            let n =
                (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
            for i in 0..4 {
                s.push(if i <= c.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
            }
        }
        s
    }

    struct TestKey {
        sk: ed25519_dalek::SigningKey,
        id: [u8; 8],
    }

    impl TestKey {
        fn new(seed: u8) -> TestKey {
            TestKey {
                sk: ed25519_dalek::SigningKey::from_bytes(&[seed; 32]),
                id: [seed, 1, 2, 3, 4, 5, 6, 7],
            }
        }

        fn public(&self) -> String {
            let mut b = b"Ed".to_vec();
            b.extend_from_slice(&self.id);
            b.extend_from_slice(&self.sk.verifying_key().to_bytes());
            format!("untrusted comment: minisign public key\n{}\n", b64(&b))
        }

        /// A signature like `minisign -S` makes; `prehashed: false` is the
        /// old form.
        fn sign_as(&self, data: &[u8], trusted: &str, prehashed: bool) -> String {
            use blake2::Digest;
            use ed25519_dalek::Signer;
            let sig = if prehashed {
                self.sk.sign(&blake2::Blake2b512::digest(data)).to_bytes()
            } else {
                self.sk.sign(data).to_bytes()
            };
            let mut line = if prehashed { b"ED".to_vec() } else { b"Ed".to_vec() };
            line.extend_from_slice(&self.id);
            line.extend_from_slice(&sig);
            let mut global = sig.to_vec();
            global.extend_from_slice(trusted.as_bytes());
            let gsig = self.sk.sign(&global).to_bytes();
            format!(
                "untrusted comment: signature\n{}\ntrusted comment: {trusted}\n{}\n",
                b64(&line),
                b64(&gsig)
            )
        }

        fn sign(&self, data: &[u8], trusted: &str) -> String {
            self.sign_as(data, trusted, true)
        }
    }

    fn check(key: &TestKey, data: &[u8], sig: &str, version: &str) -> Result<()> {
        verify_minisign(&key.public(), &mut &data[..], sig, "versolopdf-windows", version)
    }

    #[test]
    fn a_good_signature_is_accepted() {
        let k = TestKey::new(7);
        let data = b"PK pretend package";
        let sig = k.sign(data, "versolopdf-windows 1.5.0");
        check(&k, data, &sig, "1.5.0").unwrap();
        // Windows line endings in the .minisig file don't matter.
        check(&k, data, &sig.replace('\n', "\r\n"), "1.5.0").unwrap();
    }

    #[test]
    fn a_changed_package_is_refused() {
        let k = TestKey::new(7);
        let sig = k.sign(b"PK pretend package", "versolopdf-windows 1.5.0");
        assert!(check(&k, b"PK pretend package!", &sig, "1.5.0").is_err());
        assert!(check(&k, b"", &sig, "1.5.0").is_err());
    }

    #[test]
    fn a_signature_of_another_key_is_refused() {
        let mine = TestKey::new(7);
        let data = b"PK evil package";
        let attacker = TestKey::new(9);
        assert!(check(&mine, data, &attacker.sign(data, "versolopdf-windows 1.5.0"), "1.5.0").is_err());
        // The same key id with another key: still refused.
        let forged = TestKey { sk: ed25519_dalek::SigningKey::from_bytes(&[9; 32]), id: mine.id };
        assert!(check(&mine, data, &forged.sign(data, "versolopdf-windows 1.5.0"), "1.5.0").is_err());
    }

    #[test]
    fn an_old_or_other_package_cannot_pose_as_the_update() {
        let k = TestKey::new(7);
        let data = b"PK genuine but old package";
        // A genuinely signed 1.4.0 package offered as 1.5.0:
        assert!(check(&k, data, &k.sign(data, "versolopdf-windows 1.4.0"), "1.5.0").is_err());
        // The macOS package offered for Windows:
        assert!(check(&k, data, &k.sign(data, "versolopdf-macos 1.5.0"), "1.5.0").is_err());
        // The signed comment changed afterwards:
        let changed = k.sign(data, "versolopdf-windows 1.4.0").replace(
            "trusted comment: versolopdf-windows 1.4.0",
            "trusted comment: versolopdf-windows 1.5.0",
        );
        assert!(check(&k, data, &changed, "1.5.0").is_err());
    }

    #[test]
    fn the_old_unhashed_form_is_refused() {
        let k = TestKey::new(7);
        let data = b"PK package";
        let sig = k.sign_as(data, "versolopdf-windows 1.5.0", false);
        assert!(check(&k, data, &sig, "1.5.0").is_err());
    }

    #[test]
    fn broken_signatures_and_keys_are_refused() {
        let k = TestKey::new(7);
        for bad in ["", "garbage", "untrusted comment: x\n!!!\ntrusted comment: y\n!!!\n"] {
            assert!(check(&k, b"x", bad, "1.5.0").is_err(), "{bad:?}");
        }
        let sig = k.sign(b"x", "versolopdf-windows 1.5.0");
        for key in ["", "untrusted comment: x\nNOT-CONFIGURED\n", "untrusted comment: x\nRWQ=\n"] {
            assert!(verify_minisign(key, &mut &b"x"[..], &sig, "versolopdf-windows", "1.5.0").is_err());
        }
    }

    #[test]
    fn the_built_in_minisign_key_is_valid_or_missing() {
        // Until the key is made (scripts/new-update-key.ps1) the program
        // simply has no updates; a real key must be readable.
        if !UPDATE_KEY.contains("NOT-CONFIGURED") {
            assert!(key_configured(), "keys/update-key.pub is not a minisign public key");
        } else {
            assert!(!key_configured());
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn mac_bundle_is_found_in_the_package() {
        let base = std::env::temp_dir().join(format!("versolopdf-pkg-{}", std::process::id()));
        let app = base.join("VersoloPDF-9.9.9-macos").join(MAC_APP);
        std::fs::create_dir_all(program_exe(&app).parent().unwrap()).unwrap();
        std::fs::write(program_exe(&app), b"x").unwrap();
        assert_eq!(mac_bundle(&base), Some(app));
        assert_eq!(mac_bundle(&base.join("nichts")), None);
        std::fs::remove_dir_all(&base).ok();
    }
}
