//! HTTPS downloads for the update check on Windows, made by the program
//! itself with the system's own HTTP library (WinHTTP). No other program is
//! started for it. Only `https` is used, also after a redirect.

#![allow(unsafe_code)]

use std::ffi::c_void;
use std::io::Write;
use std::time::{Duration, Instant};

use windows_sys::Win32::Networking::WinHttp::{
    INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3, WINHTTP_OPTION_REDIRECT_POLICY,
    WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP, WINHTTP_OPTION_SECURE_PROTOCOLS,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen,
    WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WinHttpSetTimeouts,
};

use crate::error::{Error, Result};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn failed(what: &str) -> Error {
    let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
    // The usual ones in words (winhttp.h).
    let why = match code {
        12002 => "Zeitüberschreitung".to_string(),
        12007 => "Server nicht gefunden".to_string(),
        12029 | 12030 => "keine Verbindung zum Server".to_string(),
        12175 => "keine sichere Verbindung".to_string(),
        n => format!("Fehler {n}"),
    };
    Error::Invalid(format!("Download fehlgeschlagen: {why} ({what})"))
}

/// A WinHTTP handle, closed on drop.
struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void, what: &str) -> Result<Handle> {
        if raw.is_null() { Err(failed(what)) } else { Ok(Handle(raw)) }
    }

    fn option(&self, option: u32, value: u32) -> bool {
        // SAFETY: an open handle and a 4-byte value that lives until return.
        unsafe { WinHttpSetOption(self.0, option, (&raw const value).cast(), 4) != 0 }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: opened by WinHTTP, closed once.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// Server and path of an `https` address (no port, no user name).
fn split_url(url: &str) -> Option<(&str, String)> {
    let rest = url.strip_prefix("https://")?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let good = !host.is_empty() && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
    (good && !path.chars().any(|c| c.is_control() || c.is_whitespace())).then(|| (host, format!("/{path}")))
}

/// Writes the answer for `url` to `out` and returns the HTTP status. Stops
/// with an error after `max` bytes or `limit`.
pub fn get(url: &str, headers: &str, max: u64, limit: Duration, out: &mut dyn Write) -> Result<u32> {
    let started = Instant::now();
    let (host, path) = split_url(url).ok_or_else(|| Error::Invalid("invalid address".into()))?;
    let (agent, host, path) = (wide("VersoloPDF-update-check"), wide(host), wide(&path));
    let (verb, headers_w) = (wide("GET"), wide(headers));
    let null = std::ptr::null();
    // SAFETY: all strings end with 0 and live until the calls return; every
    // handle is checked and closed by `Handle` (request, connection,
    // session, in this order).
    let session = Handle::new(
        unsafe { WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null, null, 0) },
        "session",
    )?;
    // TLS 1.3 is not known to every Windows 10.
    if !session.option(
        WINHTTP_OPTION_SECURE_PROTOCOLS,
        WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3,
    ) && !session.option(WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2)
    {
        return Err(failed("TLS"));
    }
    if !session.option(WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP)
    {
        return Err(failed("redirect"));
    }
    // SAFETY: as above.
    unsafe { WinHttpSetTimeouts(session.0, 20_000, 20_000, 30_000, 30_000) };
    // SAFETY: as above.
    let connection = Handle::new(
        unsafe { WinHttpConnect(session.0, host.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0) },
        "connect",
    )?;
    // SAFETY: as above.
    let request = Handle::new(
        unsafe {
            WinHttpOpenRequest(
                connection.0,
                verb.as_ptr(),
                path.as_ptr(),
                null,
                null,
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            )
        },
        "request",
    )?;
    let (head, head_len) =
        if headers.is_empty() { (null, 0) } else { (headers_w.as_ptr(), headers_w.len() as u32 - 1) };
    // SAFETY: as above; no request body.
    if unsafe { WinHttpSendRequest(request.0, head, head_len, std::ptr::null(), 0, 0, 0) } == 0 {
        return Err(failed("send"));
    }
    // SAFETY: as above.
    if unsafe { WinHttpReceiveResponse(request.0, std::ptr::null_mut()) } == 0 {
        return Err(failed("answer"));
    }
    let (mut status, mut size) = (0u32, 4u32);
    // SAFETY: a 4-byte number is written to `status`.
    let ok = unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null,
            (&raw mut status).cast(),
            &mut size,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(failed("status"));
    }
    let mut buffer = vec![0u8; 1 << 16];
    let mut total = 0u64;
    loop {
        let mut read = 0u32;
        // SAFETY: at most the size of `buffer` is written to it.
        let ok =
            unsafe { WinHttpReadData(request.0, buffer.as_mut_ptr().cast(), buffer.len() as u32, &mut read) };
        if ok == 0 {
            return Err(failed("read"));
        }
        if read == 0 {
            return Ok(status);
        }
        total += u64::from(read);
        if total > max {
            return Err(Error::Invalid("Download fehlgeschlagen: Datei zu groß".into()));
        }
        if started.elapsed() > limit {
            return Err(Error::Invalid("Download fehlgeschlagen: Zeitüberschreitung".into()));
        }
        out.write_all(&buffer[..read as usize])
            .map_err(|e| Error::Invalid(format!("Download nicht gespeichert: {e}")))?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_https_addresses() {
        assert_eq!(split_url("https://a.org/b/c?d=1"), Some(("a.org", "/b/c?d=1".into())));
        assert_eq!(split_url("https://a.org"), Some(("a.org", "/".into())));
        for bad in
            ["http://a.org/", "https:///x", "https://u@a.org/", "https://a.org:8443/", "https://a.org/b c"]
        {
            assert!(split_url(bad).is_none(), "{bad}");
        }
    }

    /// Uses the network: only run on purpose (see the Windows workflow).
    #[test]
    #[ignore = "uses the network"]
    fn github_answers() {
        let mut out = Vec::new();
        let url = "https://github.com/MrMarkus42/VersoloPDF/releases/download/v1.5.4/VersoloPDF-1.5.4-windows-x64-setup.exe.minisig";
        // Over a redirect to another server, as for every release file.
        let status = get(url, "", 4096, Duration::from_secs(60), &mut out).unwrap();
        assert_eq!(status, 200);
        assert!(String::from_utf8_lossy(&out).contains("versolopdf-windows-setup 1.5.4"));
        // The size limit holds.
        assert!(get(url, "", 10, Duration::from_secs(60), &mut Vec::new()).is_err());
        assert!(crate::update::fetch_latest().unwrap().is_some());
    }
}
