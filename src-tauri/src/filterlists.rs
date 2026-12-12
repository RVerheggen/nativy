//! The filter lists apps made from the runtime block with (REWRITE_PLAN.md
//! section 6), kept fresh in one cache all apps share:
//! `<Nativy data>/filters/<group>.txt.gz`. The runtime reads each list from
//! here when it starts, and uses the copy built into it for one this cache
//! does not have, so a stale or missing cache never stops an app.
//!
//! Nativy downloads the lists the first time an app blocks, then checks once
//! a day, when such an app is made or Nativy starts. It asks the publishers
//! only, with a conditional request (ETag, Last-Modified) and nothing about
//! the user in it.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Each group's list, as in `runtime/filters/sources.json`.
pub const LISTS: [(&str, &str); 5] = [
    ("ads", "https://easylist.to/easylist/easylist.txt"),
    ("trackers", "https://easylist.to/easylist/easyprivacy.txt"),
    ("cookies", "https://filters.adtidy.org/extension/ublock/filters/18.txt"),
    ("china", "https://easylist-downloads.adblockplus.org/easylistchina.txt"),
    ("unbreak", "https://ublockorigin.github.io/uAssets/filters/unbreak.txt"),
];

/// How often the lists are checked.
const EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// The largest list taken; EasyList is about 2 MB.
const CAP: usize = 32 << 20;
const STATE_FILE: &str = "state.json";
const USER_AGENT: &str = concat!("Nativy/", env!("CARGO_PKG_VERSION"), " (filter list update)");

/// One check at a time.
static CHECKING: AtomicBool = AtomicBool::new(false);

pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("filters")
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct State {
    /// When the lists were last checked, in seconds since 1970.
    checked: u64,
    lists: HashMap<String, Validators>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct Validators {
    etag: Option<String>,
    last_modified: Option<String>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn read_state(dir: &Path) -> State {
    std::fs::read(dir.join(STATE_FILE)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

/// Whether the lists are due a check: never checked, a day gone, or a list
/// missing.
fn due(dir: &Path, state: &State, now: u64) -> bool {
    now.saturating_sub(state.checked) >= EVERY.as_secs()
        || LISTS.iter().any(|(group, _)| !dir.join(format!("{group}.txt.gz")).is_file())
}

/// Check the lists in the background when they are due; never waits.
pub fn refresh_soon(dir: PathBuf) {
    if CHECKING.swap(true, Ordering::AcqRel) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        match refresh(&dir, &LISTS, false).await {
            Ok(0) => {}
            Ok(n) => eprintln!("[nativy] Filter lists: {n} updated."),
            Err(e) => eprintln!("[nativy] Filter lists: {e}"),
        }
        CHECKING.store(false, Ordering::Release);
    });
}

/// Check `lists` when due (or now, with `force`), and replace each one the
/// publisher has changed. Returns how many changed. A list that fails keeps
/// its copy, and the others still update.
async fn refresh(dir: &Path, lists: &[(&str, &str)], force: bool) -> Result<usize, String> {
    let mut state = read_state(dir);
    if !force && !due(dir, &state, now()) {
        return Ok(0);
    }
    check(dir, lists, &mut state).await
}

async fn check(dir: &Path, lists: &[(&str, &str)], state: &mut State) -> Result<usize, String> {
    crate::util::ensure_tls_provider();
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(60))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .map_err(|e| e.to_string())?;
    let mut changed = 0;
    let mut failed = Vec::new();
    for (group, url) in lists {
        let file = dir.join(format!("{group}.txt.gz"));
        // Validators only for a copy that is still there.
        let known = if file.is_file() { state.lists.get(*group).cloned().unwrap_or_default() } else { Validators::default() };
        match fetch(&client, url, &known).await {
            Ok(None) => {}
            Ok(Some((text, validators))) => {
                crate::util::atomic_write(&file, &gzip(&text)).map_err(|e| format!("cannot write {}: {e}", file.display()))?;
                state.lists.insert(group.to_string(), validators);
                changed += 1;
            }
            Err(e) => failed.push(format!("{group}: {e}")),
        }
    }
    state.checked = now();
    let json = serde_json::to_vec_pretty(state).map_err(|e| e.to_string())?;
    crate::util::atomic_write(&dir.join(STATE_FILE), &json).map_err(|e| e.to_string())?;
    if failed.is_empty() { Ok(changed) } else { Err(format!("{changed} updated; not reached: {}", failed.join("; "))) }
}

/// The list at `url` when it changed since `known`, with its new validators.
async fn fetch(client: &reqwest::Client, url: &str, known: &Validators) -> Result<Option<(String, Validators)>, String> {
    let mut request = client.get(url);
    if let Some(etag) = &known.etag {
        request = request.header(reqwest::header::IF_NONE_MATCH, etag);
    }
    if let Some(date) = &known.last_modified {
        request = request.header(reqwest::header::IF_MODIFIED_SINCE, date);
    }
    let response = request.send().await.map_err(|e| chain(&e))?;
    if response.status() == reqwest::StatusCode::NOT_MODIFIED {
        return Ok(None);
    }
    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status().as_u16()));
    }
    let header = |name| response.headers().get(name).and_then(|v: &reqwest::header::HeaderValue| v.to_str().ok()).map(str::to_string);
    let validators = Validators { etag: header(reqwest::header::ETAG), last_modified: header(reqwest::header::LAST_MODIFIED) };
    if response.content_length().is_some_and(|n| n as usize > CAP) {
        return Err("too large".into());
    }
    let bytes = response.bytes().await.map_err(|e| e.to_string())?;
    if bytes.len() > CAP {
        return Err("too large".into());
    }
    let text = String::from_utf8(bytes.to_vec()).map_err(|_| "not text".to_string())?;
    if !looks_like_a_list(&text) {
        return Err("not a filter list".into());
    }
    Ok(Some((text, validators)))
}

/// A filter list starts with its `[Adblock …]` header or `!` comments, and
/// has rules: not an error page or a captive portal's sign-in page.
fn looks_like_a_list(text: &str) -> bool {
    let first = text.trim_start_matches('\u{feff}').lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim_start();
    let rules = text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('!') && !l.starts_with('[')).take(10).count();
    (first.starts_with('[') || first.starts_with('!')) && rules >= 10
}

/// An error with its causes: reqwest's own message leaves them out.
fn chain(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    text
}

fn gzip(text: &str) -> Vec<u8> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    // Writing to a Vec cannot fail.
    let _ = encoder.write_all(text.as_bytes());
    encoder.finish().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read};
    use std::net::TcpListener;

    #[test]
    fn the_lists_are_the_runtimes() {
        let sources: serde_json::Value =
            serde_json::from_str(include_str!("../../runtime/filters/sources.json")).unwrap();
        let theirs: Vec<(String, String)> = sources["lists"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| (l["group"].as_str().unwrap().to_string(), l["url"].as_str().unwrap().to_string()))
            .collect();
        let ours: Vec<(String, String)> = LISTS.iter().map(|(g, u)| (g.to_string(), u.to_string())).collect();
        assert_eq!(ours, theirs);
    }

    #[test]
    fn only_filter_lists_are_taken() {
        let rules = (0..10).map(|i| format!("||ads{i}.example^\n")).collect::<String>();
        assert!(looks_like_a_list(&format!("[Adblock Plus 2.0]\n! Title: EasyList\n{rules}")));
        assert!(looks_like_a_list(&format!("\u{feff}! Title: Unbreak\n{rules}")));
        assert!(!looks_like_a_list(&format!("<!doctype html><title>Sign in</title>\n{rules}")));
        assert!(!looks_like_a_list("! Title: empty\n||one.example^\n"));
    }

    /// A publisher that answers with the list and an ETag, and with 304 when
    /// asked with that ETag. Returns its address and the requests it saw.
    ///
    /// It behaves like an ordinary keep-alive server: every request on a
    /// connection is answered until the client closes it, and each connection
    /// has its own thread. A filtering proxy on the test machine (AdGuard
    /// intercepts even localhost) opens connections of its own and reset the
    /// client's when the server half-closed after one answer.
    fn publisher(list: String) -> (String, std::sync::mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (tx, list) = (tx.clone(), list.clone());
                std::thread::spawn(move || serve(stream, &list, &tx));
            }
        });
        (address, rx)
    }

    fn serve(stream: std::net::TcpStream, list: &str, requests: &std::sync::mpsc::Sender<String>) {
        let Ok(mut writer) = stream.try_clone() else { return };
        let mut reader = BufReader::new(stream);
        loop {
            let mut head = String::new();
            loop {
                let mut line = String::new();
                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => return,
                    Ok(_) if line == "\r\n" => break,
                    Ok(_) => head.push_str(&line),
                }
            }
            let answer = if head.to_ascii_lowercase().contains("if-none-match: \"v1\"") {
                "HTTP/1.1 304 Not Modified\r\nETag: \"v1\"\r\nContent-Length: 0\r\n\r\n".to_string()
            } else {
                format!("HTTP/1.1 200 OK\r\nETag: \"v1\"\r\nContent-Length: {}\r\n\r\n{list}", list.len())
            };
            if writer.write_all(answer.as_bytes()).and_then(|_| writer.flush()).is_err() {
                return;
            }
            let _ = requests.send(head);
        }
    }

    #[test]
    fn lists_download_once_then_only_when_changed() {
        let dir = std::env::temp_dir().join(format!("nativy-filters-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let rules = (0..10).map(|i| format!("||ads{i}.example^\n")).collect::<String>();
        let list = format!("[Adblock Plus 2.0]\n{rules}");
        let (address, requests) = publisher(list.clone());
        let lists = [("ads", address.as_str())];

        let changed = tauri::async_runtime::block_on(refresh(&dir, &lists, false)).unwrap();
        assert_eq!(changed, 1);
        let mut text = String::new();
        flate2::read::GzDecoder::new(std::fs::File::open(dir.join("ads.txt.gz")).unwrap()).read_to_string(&mut text).unwrap();
        assert_eq!(text, list);
        let first = requests.recv().unwrap().to_ascii_lowercase();
        assert!(first.contains("user-agent: nativy/") && !first.contains("if-none-match"), "{first}");
        assert!(!first.contains("cookie"));

        // Within a day nothing is asked; forced, the ETag goes along and the
        // copy stays.
        let state = read_state(&dir);
        assert!(state.checked > 0 && state.lists["ads"].etag.as_deref() == Some("\"v1\""));
        assert_eq!(tauri::async_runtime::block_on(refresh(&dir, &lists, true)).unwrap(), 0);
        assert!(requests.recv().unwrap().to_ascii_lowercase().contains("if-none-match: \"v1\""));
        assert!(dir.join("ads.txt.gz").is_file());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The real publishers: every list downloads and passes `looks_like_a_list`.
    #[test]
    #[ignore = "downloads the real lists"]
    fn the_real_lists_download() {
        let dir = std::env::temp_dir().join(format!("nativy-filters-real-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let changed = tauri::async_runtime::block_on(refresh(&dir, &LISTS, true)).unwrap();
        assert_eq!(changed, LISTS.len());
        for (group, _) in LISTS {
            let size = std::fs::metadata(dir.join(format!("{group}.txt.gz"))).unwrap().len();
            println!("{group}: {size} bytes gzipped");
        }
        let state = read_state(&dir);
        println!("validators: {:?}", state.lists);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_publisher_out_of_reach_keeps_the_copy() {
        let dir = std::env::temp_dir().join(format!("nativy-filters-down-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("ads.txt.gz"), gzip("old")).unwrap();
        // Nothing listens on port 9 here.
        let error = tauri::async_runtime::block_on(refresh(&dir, &[("ads", "http://127.0.0.1:9/list")], true)).unwrap_err();
        assert!(error.contains("ads:"), "{error}");
        assert!(dir.join("ads.txt.gz").is_file());
        assert!(read_state(&dir).checked > 0, "a failed check waits a day too");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
