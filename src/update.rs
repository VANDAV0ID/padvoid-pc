//! Looks for a newer PadVoid on GitHub and puts it in the place of the running one.
//!
//! The new program file is downloaded next to the other data, and has to have the size and the
//! checksum that GitHub states and to start on this PC. Only then, and only when PadVoid closes, it
//! takes the place of the old one. If any step fails, the old program file stays where it is.

use crate::{net, paths};
use serde::Deserialize;
use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

const FEED: &str = "https://api.github.com/repos/VANDAV0ID/padvoid-pc/releases/latest";
pub const PAGE: &str = "https://github.com/VANDAV0ID/padvoid-pc/releases";
/// Program files from anywhere else are refused.
const FILES: &str = "https://github.com/VANDAV0ID/padvoid-pc/releases/download/";
const PROGRAM: &str = "padvoid-pc.exe";
/// GitHub answers 60 questions per hour and address, so nobody comes close to that.
const EVERY: Duration = Duration::from_secs(6 * 3600);
const LARGEST: u64 = 200_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 3]);

impl Version {
    pub fn own() -> Self {
        Self::read(env!("CARGO_PKG_VERSION")).unwrap_or(Self([0; 3]))
    }

    /// Reads "1.2.3" or "v1.2.3". Anything else is no version that PadVoid would install.
    pub fn read(s: &str) -> Option<Self> {
        let s = s.strip_prefix('v').unwrap_or(s);
        let mut parts = s.split('.').map(|p| if p.bytes().all(|b| b.is_ascii_digit()) { p.parse().ok() } else { None });
        let v = Self([parts.next()??, parts.next()??, parts.next()??]);
        parts.next().is_none().then_some(v)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [a, b, c] = self.0;
        write!(f, "{a}.{b}.{c}")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct File {
    url: String,
    size: u64,
    /// SHA-256 as GitHub calculated it when the file was uploaded.
    sum: [u8; 32],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: Version,
    /// The page that says what is new.
    pub page: String,
    /// The program for Windows, if it can be checked.
    pub file: Option<File>,
}

#[derive(Deserialize)]
struct Answer {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
    browser_download_url: String,
}

fn hex(s: &str) -> Option<[u8; 32]> {
    let mut out = [0; 32];
    if s.len() != 64 || !s.is_ascii() {
        return None;
    }
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

fn read(text: &str) -> Result<Release, String> {
    let a: Answer = serde_json::from_str(text).map_err(|_| "GitHub sent something unexpected".to_owned())?;
    let version = Version::read(&a.tag_name).filter(|_| !a.draft && !a.prerelease).ok_or("the newest release has no usable version number")?;
    let file = a.assets.into_iter().find(|f| f.name == PROGRAM).and_then(|f| {
        let sum = hex(f.digest?.strip_prefix("sha256:")?)?;
        let fits = f.browser_download_url.starts_with(FILES) && (1..=LARGEST).contains(&f.size);
        fits.then_some(File { url: f.browser_download_url, size: f.size, sum })
    });
    let page = if a.html_url.starts_with(PAGE) { a.html_url } else { PAGE.into() };
    Ok(Release { version, page, file })
}

/// Everything that can go wrong in words of PadVoid. Windows and curl have their own.
#[cfg(test)]
const PROBLEMS: [&str; 12] = [
    "no internet connection",
    "the server refused the request",
    "the server took too long to answer",
    "GitHub sent something unexpected",
    "the newest release has no usable version number",
    "there is no program file for this PC",
    "there is no folder for it",
    "Windows does not let PadVoid change its own folder",
    "the download is not complete",
    "the download does not match its checksum",
    "the new version does not start on this PC",
    "the old versions could not be removed",
];

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Idle,
    Looking,
    Current,
    /// There is a newer version, but nothing was downloaded.
    Found(Release),
    /// How much is there, from 0 to 1.
    Loading(Release, f32),
    /// Downloaded and checked. It takes over when PadVoid closes.
    Ready(Release),
    Failed(Option<Release>, String),
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    /// This is the first start after an update.
    updated: AtomicBool,
    /// The user asked for this version by hand.
    wanted: AtomicBool,
}

impl Shared {
    fn set(&self, s: State) {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) = s;
    }
}

/// Set when PadVoid should open again right after it has closed.
static AGAIN: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Default)]
pub struct Updater {
    shared: Arc<Shared>,
    checked: Option<Instant>,
}

impl Updater {
    /// A fixed picture for tests of the settings page.
    #[cfg(test)]
    pub fn showing(state: State, updated: bool) -> Self {
        let u = Self::default();
        u.shared.set(state);
        u.shared.updated.store(updated, Ordering::Relaxed);
        u
    }

    /// One of every kind that has something to say.
    #[cfg(test)]
    pub fn samples() -> Vec<Self> {
        let file = File { url: String::new(), size: 1, sum: [0; 32] };
        let r = Release { version: Version([0, 99, 10]), page: PAGE.into(), file: Some(file) };
        let failed = |why: &str| State::Failed(Some(r.clone()), why.into());
        let mut v = vec![State::Looking, State::Current, State::Found(r.clone()), State::Loading(r.clone(), 0.5), State::Ready(r.clone())];
        v.extend(PROBLEMS.map(failed));
        let mut all: Vec<Self> = v.into_iter().map(|s| Self::showing(s, false)).collect();
        all.push(Self::showing(State::Current, true));
        all
    }

    pub fn state(&self) -> State {
        let s = self.shared.state.lock().unwrap_or_else(PoisonError::into_inner).clone();
        match s {
            State::Loading(r, _) => {
                let there = part(&r).and_then(|p| std::fs::metadata(p).ok()).map_or(0, |m| m.len());
                let all = r.file.as_ref().map_or(1, |f| f.size.max(1));
                State::Loading(r, (there as f32 / all as f32).min(1.0))
            }
            s => s,
        }
    }

    pub fn updated(&self) -> bool {
        self.shared.updated.load(Ordering::Relaxed)
    }

    fn busy(&self) -> bool {
        matches!(*self.shared.state.lock().unwrap_or_else(PoisonError::into_inner), State::Looking | State::Loading(..))
    }

    /// Called again and again while PadVoid runs. Looks at the start, and later twice a day.
    pub fn tick(&mut self, look: bool, install: bool) {
        let first = self.checked.is_none();
        if self.checked.is_some_and(|t| t.elapsed() < EVERY * 2) {
            return;
        }
        self.checked = Some(Instant::now());
        let shared = self.shared.clone();
        let ready = matches!(self.state(), State::Ready(_));
        std::thread::spawn(move || {
            if first {
                clean(&shared);
            }
            if look && !ready {
                search(&shared, install, false);
            }
        });
    }

    pub fn check_now(&mut self, install: bool) {
        if !self.busy() {
            self.shared.set(State::Looking);
            let shared = self.shared.clone();
            std::thread::spawn(move || search(&shared, install, true));
        }
    }

    /// Downloads the version that was found.
    pub fn get(&mut self) {
        if let State::Found(r) | State::Failed(Some(r), _) = self.state() {
            self.shared.wanted.store(true, Ordering::Relaxed);
            self.shared.set(State::Loading(r.clone(), 0.0));
            let shared = self.shared.clone();
            std::thread::spawn(move || fetch(&shared, r));
        }
    }

    /// Opens PadVoid again after the next [`Self::leave`].
    pub fn restart(&self) {
        self.shared.wanted.store(true, Ordering::Relaxed);
        AGAIN.store(true, Ordering::Relaxed);
    }

    /// The last step, when the window has closed.
    pub fn leave(&self, install: bool) {
        if let State::Ready(r) = self.state()
            && (install || self.shared.wanted.load(Ordering::Relaxed))
            && let (Some(file), Some(new), Ok(exe)) = (&r.file, staged(&r), std::env::current_exe())
            && let Err(e) = replace(&exe, &new, file)
        {
            eprintln!("The update was not installed: {e}");
        }
    }
}

/// Starts the program file again if [`Updater::restart`] was called. The last thing that `main` does.
pub fn again() {
    if AGAIN.load(Ordering::Relaxed)
        && let Ok(exe) = std::env::current_exe()
    {
        let _ = Command::new(exe).args(std::env::args_os().skip(1)).spawn();
    }
}

/// Whether this program can put a new one in its place. Others only get a link.
pub fn can_install() -> bool {
    cfg!(any(test, all(windows, target_arch = "x86_64", not(debug_assertions))))
}

fn folder() -> Option<PathBuf> {
    paths::cache().map(|c| c.join("updates"))
}

fn staged(r: &Release) -> Option<PathBuf> {
    folder().map(|f| f.join(format!("padvoid-pc-{}.exe", r.version)))
}

fn part(r: &Release) -> Option<PathBuf> {
    folder().map(|f| f.join(format!("padvoid-pc-{}-part.exe", r.version)))
}

fn search(shared: &Shared, install: bool, by_hand: bool) {
    shared.set(State::Looking);
    let age = if by_hand { Duration::ZERO } else { EVERY };
    let answer = if by_hand { net::download(FEED) } else { net::cached("release.json", FEED, age) };
    let r = match answer.and_then(|t| read(&t)) {
        Ok(r) => r,
        Err(e) => return shared.set(State::Failed(None, e)),
    };
    if r.version <= Version::own() {
        return shared.set(State::Current);
    }
    if !can_install() || r.file.is_none() {
        return shared.set(State::Found(r));
    }
    let there = staged(&r).zip(r.file.as_ref()).is_some_and(|(p, f)| verify(&p, f).is_ok());
    match (there, install) {
        (true, _) => shared.set(State::Ready(r)),
        (_, true) => fetch(shared, r),
        _ => shared.set(State::Found(r)),
    }
}

fn fetch(shared: &Shared, r: Release) {
    shared.set(State::Loading(r.clone(), 0.0));
    let done = || -> Result<(), String> {
        let (file, folder) = (r.file.as_ref().ok_or("there is no program file for this PC")?, folder().ok_or("there is no folder for it")?);
        let (part, new) = (part(&r).ok_or("there is no folder for it")?, staged(&r).ok_or("there is no folder for it")?);
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        writable()?;
        net::download_to(&file.url, &part, file.size)?;
        verify(&part, file).and_then(|()| starts(&part, r.version)).inspect_err(|_| {
            let _ = std::fs::remove_file(&part);
        })?;
        std::fs::rename(&part, &new).map_err(|e| e.to_string())
    };
    match done() {
        Ok(()) => shared.set(State::Ready(r)),
        Err(e) => shared.set(State::Failed(Some(r), e)),
    }
}

/// Finds out early if PadVoid lies in a folder that only an administrator may change.
fn writable() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let test = beside(&exe, "test");
    std::fs::write(&test, "").map_err(|_| "Windows does not let PadVoid change its own folder".to_owned())?;
    std::fs::remove_file(&test).map_err(|e| e.to_string())
}

/// The size and the checksum have to be the ones that GitHub states.
fn verify(path: &Path, file: &File) -> Result<(), String> {
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let size = f.metadata().map_err(|e| e.to_string())?.len();
    if size != file.size {
        return Err("the download is not complete".into());
    }
    let mut sum = Sha256::new();
    let mut block = vec![0; 1 << 16];
    loop {
        match f.read(&mut block).map_err(|e| e.to_string())? {
            0 => break,
            n => sum.add(&block[..n]),
        }
    }
    if sum.finish() == file.sum { Ok(()) } else { Err("the download does not match its checksum".into()) }
}

/// Asks the new program for its version, so that one that does not run here is never installed.
fn starts(path: &Path, version: Version) -> Result<(), String> {
    let broken = || "the new version does not start on this PC".to_owned();
    let mut cmd = Command::new(path);
    cmd.arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    net::hide(&mut cmd);
    let mut child = cmd.spawn().map_err(|_| broken())?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            // A virus scanner may look at the file first.
            Ok(None) if start.elapsed() < Duration::from_secs(40) => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(broken());
            }
        }
    }
    let mut text = String::new();
    let read = child.stdout.take().map(|mut o| o.read_to_string(&mut text));
    if matches!(read, Some(Ok(_))) && text.trim() == format!("PadVoid {version}") { Ok(()) } else { Err(broken()) }
}

fn beside(exe: &Path, ending: &str) -> PathBuf {
    let mut name = exe.file_name().unwrap_or_default().to_owned();
    name.push(".");
    name.push(ending);
    exe.with_file_name(name)
}

/// Puts the new program file in the place of the old one. Windows lets a running program be renamed,
/// but not overwritten.
fn replace(exe: &Path, new: &Path, file: &File) -> Result<(), String> {
    let copy = beside(exe, "new");
    let clear = |e: String| {
        let _ = std::fs::remove_file(&copy);
        e
    };
    std::fs::copy(new, &copy).map_err(|e| clear(e.to_string()))?;
    verify(&copy, file).map_err(clear)?;
    // An older one may still be in use by an open viewer.
    let old = (0..20)
        .map(|i| beside(exe, &format!("old{i}")))
        .find(|p| !p.exists() || std::fs::remove_file(p).is_ok())
        .ok_or("the old versions could not be removed")
        .map_err(|e| clear(e.into()))?;
    std::fs::rename(exe, &old).map_err(|e| clear(e.to_string()))?;
    if let Err(e) = std::fs::rename(&copy, exe) {
        let back = std::fs::rename(&old, exe);
        return Err(clear(back.map_or_else(|b| format!("{e}, and the old version is now {}: {b}", old.display()), |()| e.to_string())));
    }
    let _ = std::fs::remove_file(new);
    Ok(())
}

/// Removes what an update has left behind.
fn clean(shared: &Shared) {
    if let Ok(exe) = std::env::current_exe() {
        let old: Vec<PathBuf> = (0..20).map(|i| beside(&exe, &format!("old{i}"))).filter(|p| p.exists()).collect();
        shared.updated.store(!old.is_empty(), Ordering::Relaxed);
        // The old program needs a moment to close after a restart. What is still in use has to wait.
        for _ in 0..20 {
            if old.iter().filter(|p| p.exists()).all(|p| std::fs::remove_file(p).is_ok()) {
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        let _ = std::fs::remove_file(beside(&exe, "new"));
    }
    // Program files of this version and older ones are of no use any more.
    for entry in folder().and_then(|f| std::fs::read_dir(f).ok()).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(middle) = name.strip_prefix("padvoid-pc-").and_then(|n| n.strip_suffix(".exe")) else { continue };
        if Version::read(middle.strip_suffix("-part").unwrap_or(middle)).is_some_and(|v| v <= Version::own()) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// SHA-256 as in FIPS 180-4.
struct Sha256 {
    state: [u32; 8],
    rest: Vec<u8>,
    length: u64,
}

impl Sha256 {
    /// The first 32 bits of the fractional parts of the square roots of the first eight primes, and
    /// below the ones of the cube roots of the first 64.
    fn new() -> Self {
        let state = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
        Self { state, rest: Vec::with_capacity(64), length: 0 }
    }

    #[rustfmt::skip]
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];

    fn block(state: &mut [u32; 8], block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for (w, b) in w.iter_mut().zip(block.as_chunks().0) {
            *w = u32::from_be_bytes(*b);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ w[i - 15] >> 3;
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ w[i - 2] >> 10;
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        for (k, w) in Self::K.iter().zip(w) {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let t1 = h.wrapping_add(s1).wrapping_add(e & f ^ !e & g).wrapping_add(*k).wrapping_add(w);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let t2 = s0.wrapping_add(a & b ^ a & c ^ b & c);
            (h, g, f, e, d, c, b, a) = (g, f, e, d.wrapping_add(t1), c, b, a, t1.wrapping_add(t2));
        }
        for (s, v) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *s = s.wrapping_add(v);
        }
    }

    fn add(&mut self, data: &[u8]) {
        self.length += data.len() as u64;
        self.rest.extend_from_slice(data);
        let whole = self.rest.len() / 64 * 64;
        for block in self.rest[..whole].as_chunks().0 {
            Self::block(&mut self.state, block);
        }
        self.rest.drain(..whole);
    }

    fn finish(mut self) -> [u8; 32] {
        let bits = self.length * 8;
        self.rest.push(0x80);
        while self.rest.len() % 64 != 56 {
            self.rest.push(0);
        }
        self.rest.extend(bits.to_be_bytes());
        for block in self.rest.as_chunks().0 {
            Self::block(&mut self.state, block);
        }
        let mut out = [0; 32];
        for (o, s) in out.as_chunks_mut().0.iter_mut().zip(self.state) {
            *o = s.to_be_bytes();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sum(data: &[u8]) -> [u8; 32] {
        let mut s = Sha256::new();
        // In uneven pieces, because a download does not come in whole blocks either.
        for part in data.chunks(37) {
            s.add(part);
        }
        s.finish()
    }

    /// Examples from the standard and from NIST's test suite.
    #[test]
    fn checksums_follow_the_standard() {
        for (data, want) in [
            (Vec::new(), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
            (b"abc".to_vec(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
            (
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq".to_vec(),
                "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
            ),
            (vec![b'a'; 1_000_000], "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"),
        ] {
            assert_eq!(sum(&data), hex(want).unwrap());
        }
    }

    #[test]
    fn versions_are_compared_as_numbers() {
        let v = |s| Version::read(s).unwrap();
        assert!(v("v0.10.0") > v("0.9.9") && v("1.0.0") > v("0.99.99") && v("v0.8.0") == v("0.8.0"));
        assert_eq!(v("v0.8.12").to_string(), "0.8.12");
        for bad in ["", "v", "1", "1.2", "1.2.3.4", "1.2.x", "1.2.3-beta", "+1.2.3", "1..3", "99999999999.0.0"] {
            assert_eq!(Version::read(bad), None, "{bad}");
        }
        assert!(Version::own() >= v("0.8.0"));
    }

    fn answer(tag: &str, url: &str, digest: &str) -> String {
        format!(
            r#"{{"tag_name": "{tag}", "html_url": "https://github.com/VANDAV0ID/padvoid-pc/releases/tag/{tag}", "draft": false, "prerelease": false,
            "assets": [{{"name": "film.mp4", "size": 5, "digest": null, "browser_download_url": "x"}},
            {{"name": "padvoid-pc.exe", "size": 3, "digest": {digest}, "browser_download_url": "{url}"}}]}}"#
        )
    }

    #[test]
    fn only_checked_files_of_this_project_are_accepted() {
        let url = format!("{FILES}v9.1.0/padvoid-pc.exe");
        let abc = "\"sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\"";
        let r = read(&answer("v9.1.0", &url, abc)).unwrap();
        assert_eq!((r.version, r.file.as_ref().map(|f| f.size)), (Version([9, 1, 0]), Some(3)));
        assert_eq!(read(&answer("v9.1.0", "https://github.com/else/padvoid-pc.exe", abc)).unwrap().file, None);
        assert_eq!(read(&answer("v9.1.0", "http://github.com/VANDAV0ID/padvoid-pc/releases/download/a", abc)).unwrap().file, None);
        for digest in ["null", "\"\"", "\"sha256:12\"", "\"md5:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\""] {
            assert_eq!(read(&answer("v9.1.0", &url, digest)).unwrap().file, None, "{digest}");
        }
        assert!(read(&answer("nightly", &url, abc)).is_err());
        assert!(read(&answer("v9.1.0", &url, abc).replace("\"draft\": false", "\"draft\": true")).is_err());
        assert!(read("<html>").is_err());
    }

    /// A folder of its own that goes away again.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let f = std::env::temp_dir().join(format!("padvoid-update-{}-{name}", std::process::id()));
            std::fs::create_dir_all(&f).unwrap();
            Self(f)
        }

        fn names(&self) -> Vec<String> {
            let mut v: Vec<String> = std::fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
            v.sort();
            v
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_new_program_file_takes_the_place_of_the_old_one() {
        let f = Folder::new("replace");
        let (exe, new) = (f.0.join("my padvoid.exe"), f.0.join("staged.exe"));
        std::fs::write(&exe, "old").unwrap();
        std::fs::write(&new, "abc").unwrap();
        let file = File { url: String::new(), size: 3, sum: sum(b"abc") };
        replace(&exe, &new, &file).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"abc");
        assert_eq!(f.names(), ["my padvoid.exe", "my padvoid.exe.old0"]);
        assert_eq!(std::fs::read(beside(&exe, "old0")).unwrap(), b"old");
    }

    #[test]
    fn a_damaged_download_changes_nothing() {
        let f = Folder::new("damaged");
        let (exe, new) = (f.0.join("padvoid-pc.exe"), f.0.join("staged.exe"));
        std::fs::write(&exe, "old").unwrap();
        let file = File { url: String::new(), size: 3, sum: sum(b"abc") };
        for bad in ["abd", "ab", "", "abcd"] {
            std::fs::write(&new, bad).unwrap();
            assert!(replace(&exe, &new, &file).is_err(), "{bad}");
            assert_eq!(std::fs::read(&exe).unwrap(), b"old");
            assert_eq!(f.names(), ["padvoid-pc.exe", "staged.exe"]);
        }
        assert!(replace(&exe, &f.0.join("nothing.exe"), &file).is_err());
        assert_eq!(f.names(), ["padvoid-pc.exe", "staged.exe"]);
    }

    #[test]
    fn every_problem_is_known_to_the_translations() {
        let source = include_str!("update.rs");
        for p in PROBLEMS {
            assert!(source.matches(p).count() + include_str!("net.rs").matches(p).count() >= 2, "{p}");
        }
    }

    /// Asks GitHub for real: `cargo test the_real_release -- --ignored`.
    #[test]
    #[ignore = "needs the internet"]
    fn the_real_release_can_be_read() {
        let r = read(&net::download(FEED).unwrap()).unwrap();
        eprintln!("{r:?}");
        assert!(r.version >= Version([0, 4, 0]) && r.file.is_some());
    }
}
