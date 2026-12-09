//! `/etc/default/locale` management — the file written by Debian's
//! `update-locale` and read by PAM (`pam_env`) at login.
//!
//! Format: shell-style `KEY=value` assignments, `#` comments, blank
//! lines. Edits preserve file order and comments.

use std::fs;
use std::io;
use std::path::Path;

/// Locale/category keys update-locale manages.
pub const LOCALE_KEYS: &[&str] = &[
    "LANG",
    "LANGUAGE",
    "LC_ALL",
    "LC_ADDRESS",
    "LC_COLLATE",
    "LC_CTYPE",
    "LC_IDENTIFICATION",
    "LC_MEASUREMENT",
    "LC_MESSAGES",
    "LC_MONETARY",
    "LC_NAME",
    "LC_NUMERIC",
    "LC_PAPER",
    "LC_TELEPHONE",
    "LC_TIME",
];

/// Value characters safe to write unquoted into a shell-sourced file.
fn valid_value(v: &str) -> bool {
    v.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '@' | ':' | ','))
}

fn key_at(line: &str) -> Option<&str> {
    let line = line.trim_start();
    if line.starts_with('#') || line.is_empty() {
        return None;
    }
    let end = line.find('=')?;
    let key = line[..end].trim();
    if key.is_empty() {
        None
    } else {
        Some(key)
    }
}

/// Value of `key` in the file text; surrounding quotes stripped.
pub fn get(text: &str, key: &str) -> Option<String> {
    for line in text.lines() {
        if key_at(line) == Some(key) {
            let v = line.split_once('=')?.1.trim();
            return Some(v.trim_matches('"').trim_matches('\'').to_string());
        }
    }
    None
}

/// Set `key=value`, replacing the existing assignment in place or
/// appending at end. Preserves comments and ordering.
pub fn set(text: &str, key: &str, value: &str) -> Result<String, String> {
    if !LOCALE_KEYS.contains(&key) {
        return Err(format!("unknown locale key: {key}"));
    }
    if !valid_value(value) {
        return Err(format!("unsafe value for {key}: {value:?}"));
    }
    let mut out = String::new();
    let mut replaced = false;
    for line in text.lines() {
        if key_at(line) == Some(key) {
            if !replaced {
                out.push_str(&format!("{key}={value}\n"));
                replaced = true;
            }
            // Drop later duplicates — shell sourcing applies the LAST
            // assignment, so a stale duplicate would silently override
            // the value just written.
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    if !replaced {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&format!("{key}={value}\n"));
    }
    Ok(out)
}

/// Remove all assignments of `key`. Returns the new text.
pub fn unset(text: &str, key: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        if key_at(line) != Some(key) {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// Read `path` (missing file → empty text).
pub fn read(path: &Path) -> io::Result<String> {
    match fs::read_to_string(path) {
        Ok(t) => Ok(t),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e),
    }
}

/// Atomically write `text` to `path`.
pub fn write(path: &Path, text: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut tmp = path.as_os_str().to_os_string();
    tmp.push(".tmp");
    let tmp = Path::new(&tmp);
    fs::write(tmp, text)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(tmp, fs::Permissions::from_mode(0o644))?;
    }
    fs::rename(tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_reads_quoted_and_unquoted_aaa() {
        let text = "# header\nLANG=\"en_US.UTF-8\"\nLC_TIME='C'\n";
        assert_eq!(get(text, "LANG").as_deref(), Some("en_US.UTF-8"));
        assert_eq!(get(text, "LC_TIME").as_deref(), Some("C"));
        assert_eq!(get(text, "LC_ALL"), None);
    }

    #[test]
    fn set_replaces_in_place_preserving_comments_aaa() {
        let text = "# system locale\nLANG=C\nLC_TIME=de_DE.UTF-8\n";
        let out = set(text, "LANG", "fr_FR.UTF-8").unwrap();
        assert_eq!(
            out,
            "# system locale\nLANG=fr_FR.UTF-8\nLC_TIME=de_DE.UTF-8\n"
        );
    }

    #[test]
    fn set_appends_when_absent_aaa() {
        let out = set("# only a comment\n", "LANG", "C.UTF-8").unwrap();
        assert!(out.contains("LANG=C.UTF-8"));
        assert!(out.starts_with("# only a comment"));
    }

    #[test]
    fn set_drops_duplicate_assignments_aaa() {
        // A stale later assignment would override the new value when
        // the file is shell-sourced — duplicates must be removed.
        let text = "LANG=C\nLC_TIME=UTC\nLANG=en_US.UTF-8\n";
        let out = set(text, "LANG", "fr_FR.UTF-8").unwrap();
        assert_eq!(out, "LANG=fr_FR.UTF-8\nLC_TIME=UTC\n");
    }

    #[test]
    fn set_rejects_unknown_key_and_unsafe_value_aaa() {
        assert!(set("", "PATH", "x").is_err());
        assert!(set("", "LANG", "x; rm -rf /").is_err());
    }

    #[test]
    fn unset_removes_key_aaa() {
        let out = unset("LANG=C\nLC_TIME=UTC\n# c\n", "LANG");
        assert_eq!(out, "LC_TIME=UTC\n# c\n");
    }

    #[test]
    fn write_and_read_roundtrip_aaa() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("locale");
        write(&path, "LANG=C.UTF-8\n").unwrap();
        assert_eq!(read(&path).unwrap(), "LANG=C.UTF-8\n");
        assert_eq!(read(&tmp.path().join("missing")).unwrap(), "");
    }
}
