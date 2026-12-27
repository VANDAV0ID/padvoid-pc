//! Downloads with a local cache, and just enough HTML reading to find labelled values.

use crate::paths;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// Names the app honestly, so that a website can recognise it and refuse it.
const USER_AGENT: &str = concat!("PadVoid/", env!("CARGO_PKG_VERSION"), " (desktop controller tester)");

/// Keeps a console window from flashing up.
pub fn hide(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

/// Uses the curl that ships with Windows 10 and later and with most Linux distributions.
fn curl(url: &str, seconds: u32, most: u64, file: Option<&Path>) -> Result<Vec<u8>, String> {
    let curl = if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        PathBuf::from(root).join("System32").join("curl.exe")
    } else {
        PathBuf::from("curl")
    };
    let mut cmd = Command::new(curl);
    cmd.args(["--silent", "--show-error", "--fail", "--location", "--proto", "=https", "--proto-redir", "=https"])
        .args(["--max-time", &seconds.to_string(), "--max-filesize", &most.to_string(), "--user-agent", USER_AGENT]);
    if let Some(f) = file {
        cmd.arg("--output").arg(f);
    }
    cmd.args(["--", url]);
    hide(&mut cmd);
    let out = cmd.output().map_err(|e| format!("could not start curl: {e}"))?;
    if out.status.success() {
        return Ok(out.stdout);
    }
    Err(match out.status.code() {
        Some(6 | 7) => "no internet connection".into(),
        Some(22) => "the server refused the request".into(),
        Some(28) => "the server took too long to answer".into(),
        _ => String::from_utf8_lossy(&out.stderr).trim().to_owned(),
    })
}

pub fn download(url: &str) -> Result<String, String> {
    curl(url, 25, 16_000_000, None).map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Saves a file of a known size.
pub fn download_to(url: &str, file: &Path, size: u64) -> Result<(), String> {
    curl(url, 900, size, Some(file)).map(|_| ())
}

/// A download that is kept for `max_age`. `file` must be a plain file name.
pub fn cached(file: &str, url: &str, max_age: Duration) -> Result<String, String> {
    cached_as(file, url, max_age, |t| Ok(t.to_owned()))
}

/// Like [`cached`], but stores only what `keep` takes from the answer.
pub fn cached_as(
    file: &str,
    url: &str,
    max_age: Duration,
    keep: impl FnOnce(&str) -> Result<String, String>,
) -> Result<String, String> {
    let path = paths::cache().map(|d| d.join(file));
    let read = |p: &PathBuf| std::fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).into_owned());
    if let Some(p) = &path {
        let fresh = std::fs::metadata(p)
            .and_then(|m| m.modified())
            .is_ok_and(|t| t.elapsed().is_ok_and(|age| age < max_age));
        if fresh && let Some(text) = read(p) {
            return Ok(text);
        }
    }
    match download(url).and_then(|t| keep(&t)) {
        Ok(text) => {
            if let Some(p) = &path {
                // A failed write only means that the next lookup downloads again.
                let _ = paths::write(p, &text);
            }
            Ok(text)
        }
        // An outdated copy is better than nothing.
        Err(e) => path.as_ref().and_then(read).ok_or(e),
    }
}

/// One piece of a page: the text, and the tag that came right before it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub tag: String,
    pub text: String,
}

/// Splits a page into its visible texts, in order.
pub fn pieces(html: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut rest = html;
    let mut tag = String::new();
    while !rest.is_empty() {
        let open = rest.find('<').unwrap_or(rest.len());
        let text = unescape(&rest[..open]);
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if !text.is_empty() {
            out.push(Piece { tag: tag.clone(), text });
        }
        rest = &rest[open..];
        if rest.is_empty() {
            break;
        }
        if rest.starts_with("<!--") {
            rest = rest.find("-->").map_or("", |i| &rest[i + 3..]);
            continue;
        }
        let end = tag_end(rest);
        let name: String =
            rest[1..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '/').collect::<String>().to_ascii_lowercase();
        rest = &rest[end..];
        if name == "script" || name == "style" {
            let close = format!("</{name}");
            let lower = rest.to_ascii_lowercase();
            rest = lower.find(&close).map_or("", |i| &rest[i..]);
        } else {
            tag = name;
        }
    }
    out
}

/// Length of the tag at the start of `s`. A `>` inside quotes does not end it.
fn tag_end(s: &str) -> usize {
    let mut quote = None;
    for (i, c) in s.char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if q == c => quote = None,
            (None, '>') => return i + 1,
            _ => {}
        }
    }
    s.len()
}

pub fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_owned();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.char_indices().take(12).find(|(_, c)| *c == ';').map(|(i, _)| i);
        let decoded = end.and_then(|e| {
            let name = &rest[1..e];
            let c = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                _ => {
                    let n = name.strip_prefix('#')?;
                    let code = match n.strip_prefix(['x', 'X']) {
                        Some(h) => u32::from_str_radix(h, 16).ok()?,
                        None => n.parse().ok()?,
                    };
                    char::from_u32(code)?
                }
            };
            Some((c, e + 1))
        });
        let (c, skip) = decoded.unwrap_or(('&', 1));
        out.push(c);
        rest = &rest[skip..];
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_become_texts_in_order() {
        let html = "<h3 title='a > b'>One &amp; two</h3><script>if (a<b) '<p>no</p>'</script>\
                    <!-- <p>no</p> --><p>  Three\n four </p><style>x</style>5&nbsp;ms";
        let p: Vec<(String, String)> = pieces(html).into_iter().map(|p| (p.tag, p.text)).collect();
        let want = [("h3", "One & two"), ("p", "Three four"), ("/style", "5 ms")];
        assert_eq!(p, want.map(|(a, b)| (a.to_owned(), b.to_owned())));
    }

    #[test]
    fn broken_pages_do_not_panic() {
        for s in ["<", "<a", "<script>", "a<!--", "&", "&#xZZ;", "&#9999999999;", "<p title='", "é&é;<é>é"] {
            pieces(s);
        }
        assert_eq!(unescape("&#8226;&#x41;&bogus;&"), "\u{2022}A&bogus;&");
    }
}
