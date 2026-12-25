//! Cross-platform UTF-16 wide string and Win32 command-line helpers.
//!
//! Pure-Rust encoding, surrogate-safe fixed-buffer truncation, and Windows
//! command-line quoting helpers live here so they are exhaustively tested on
//! both Linux and Windows CI.

use crate::error::{Win32Error, Win32Result};

/// Encodes `value` as a NUL-terminated UTF-16 vector (`PCWSTR`-compatible).
///
/// Rejects strings containing interior NUL (`'\0'`) characters to prevent
/// silent truncation at Win32 API boundaries.
pub fn to_wide_null(name: &'static str, value: &str) -> Win32Result<Vec<u16>> {
    if value.contains('\0') {
        return Err(Win32Error::InvalidParameter {
            name,
            reason: "string must not contain interior NUL characters".to_owned(),
        });
    }
    let mut wide: Vec<u16> = value.encode_utf16().collect();
    wide.push(0);
    Ok(wide)
}

/// Decodes a NUL-terminated (or full-length) UTF-16 buffer into a Rust [`String`],
/// stopping at the first `0u16`.
#[must_use]
pub fn from_wide_null_terminated(buf: &[u16]) -> String {
    let end = buf.iter().position(|&unit| unit == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Copies `value` into a fixed-size UTF-16 buffer `dest` (such as
/// `NOTIFYICONDATAW::szTip`), stripping NUL characters, never splitting UTF-16
/// surrogate pairs, and always guaranteeing a trailing `0u16` terminator when
/// `N > 0`.
///
/// Returns the number of non-NUL UTF-16 code units written.
pub fn write_wide_truncating<const N: usize>(dest: &mut [u16; N], value: &str) -> usize {
    dest.fill(0);
    if N <= 1 {
        return 0;
    }

    let max_units = N - 1;
    let mut written = 0usize;
    let mut scratch = [0u16; 2];

    for ch in value.chars() {
        if ch == '\0' {
            continue;
        }
        let encoded = ch.encode_utf16(&mut scratch);
        if written + encoded.len() > max_units {
            break;
        }
        dest[written..written + encoded.len()].copy_from_slice(encoded);
        written += encoded.len();
    }

    dest[written] = 0;
    written
}

/// Formats an executable path and optional arguments into a Windows `Run`
/// registry value command line using `CommandLineToArgvW`-compatible quoting.
///
/// Rejects empty executable paths and any string containing control characters
/// (`'\0'`, `'\r'`, `'\n'`) to prevent command-line injection into `HKCU\...\Run`.
pub fn format_win32_command_line(exe_path: &str, args: &[&str]) -> Win32Result<String> {
    let trimmed_exe = exe_path.trim();
    if trimmed_exe.is_empty() {
        return Err(Win32Error::InvalidParameter {
            name: "exe_path",
            reason: "executable path must not be empty".to_owned(),
        });
    }
    validate_no_control_chars("exe_path", trimmed_exe)?;
    if trimmed_exe.contains('"') {
        return Err(Win32Error::InvalidParameter {
            name: "exe_path",
            reason: "executable path must not contain double-quote characters".to_owned(),
        });
    }

    let mut out = String::with_capacity(trimmed_exe.len() + 16);
    // Always quote the executable path so paths with spaces (e.g. `C:\Program Files\...`)
    // are immune to Windows CreateProcess unquoted-path ambiguity.
    out.push('"');
    out.push_str(trimmed_exe);
    out.push('"');

    for arg in args {
        validate_no_control_chars("args", arg)?;
        out.push(' ');
        append_windows_quoted_arg(&mut out, arg);
    }

    Ok(out)
}

/// Extracts the executable path token from a Windows `HKCU\...\Run` command
/// string (supporting both quoted `"C:\Path With Spaces\app.exe" --flag` and
/// unquoted `C:\Path\app.exe --flag` forms).
#[must_use]
pub fn extract_command_line_executable(command_line: &str) -> Option<&str> {
    let trimmed = command_line.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(after_open) = trimmed.strip_prefix('"') {
        let end = after_open.find('"')?;
        let exe = &after_open[..end];
        if exe.is_empty() { None } else { Some(exe) }
    } else {
        trimmed.split_whitespace().next()
    }
}

fn validate_no_control_chars(name: &'static str, value: &str) -> Win32Result<()> {
    if value.chars().any(|c| c == '\0' || c == '\r' || c == '\n') {
        return Err(Win32Error::InvalidParameter {
            name,
            reason: "value must not contain NUL, CR, or LF characters".to_owned(),
        });
    }
    Ok(())
}

fn append_windows_quoted_arg(out: &mut String, arg: &str) {
    let needs_quotes = arg.is_empty() || arg.bytes().any(|b| b == b' ' || b == b'\t' || b == b'"');
    if !needs_quotes {
        out.push_str(arg);
        return;
    }

    out.push('"');
    let mut backslashes = 0usize;
    for ch in arg.chars() {
        match ch {
            '\\' => backslashes += 1,
            '"' => {
                // Double preceding backslashes and escape the quote.
                for _ in 0..(backslashes * 2 + 1) {
                    out.push('\\');
                }
                out.push('"');
                backslashes = 0;
            }
            _ => {
                for _ in 0..backslashes {
                    out.push('\\');
                }
                backslashes = 0;
                out.push(ch);
            }
        }
    }
    // Double trailing backslashes before the closing quote.
    for _ in 0..(backslashes * 2) {
        out.push('\\');
    }
    out.push('"');
}
