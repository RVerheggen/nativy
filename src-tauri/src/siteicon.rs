//! An app's default icon: the site's own icon, fetched from the site itself.
//!
//! pake-cli can fetch icons too, but it first asks third-party logo services
//! (logo.dev, Brandfetch, Clearbit, Google) and so tells them which sites you
//! turn into apps. Nativy only asks the site: the icons its HTML and its web
//! app manifest declare, then `/favicon.ico`. pake-cli converts whatever
//! image it gets into each platform's icon format.

use crate::error::{AppError, AppResult};
use crate::util;
use reqwest::Url;
use serde::Serialize;
use std::path::Path;
use std::time::Duration;

/// Enough of a page to reach its `<head>`.
const PAGE_CAP: usize = 2 * 1024 * 1024;
const MANIFEST_CAP: usize = 512 * 1024;
/// Same limit as icons the user picks.
const ICON_CAP: usize = 4 * 1024 * 1024;
/// Downloads tried before settling for the best so far.
const MAX_DOWNLOADS: usize = 6;
/// Sharp at every size an app icon is shown; stop looking once found.
const GOOD_ENOUGH: u32 = 256;
/// Score of a scalable (SVG) icon.
const SCALABLE: u32 = 1024;
/// Some sites refuse requests that don't look like a browser.
const USER_AGENT: &str = concat!(
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36 Nativy/",
    env!("CARGO_PKG_VERSION")
);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteIcon {
    /// The downloaded image, in Nativy's folder for fetched icons.
    pub path: String,
    /// Pixel size of the image; `None` when it scales (SVG) or Nativy cannot
    /// read its size (JPEG, WebP).
    pub size: Option<u32>,
    /// Host name the icon came from, for "From youtube.com".
    pub host: String,
}

#[derive(Debug, Clone)]
struct Candidate {
    href: String,
    /// Size the page claims, used to try the best ones first.
    declared: u32,
}

/// Fetch `page`'s icon into `dest_dir`. Fails when the site offers none
/// Nativy can use.
pub async fn fetch(page: &str, dest_dir: &Path) -> AppResult<SiteIcon> {
    util::ensure_tls_provider();
    let page_url = Url::parse(page).map_err(|_| AppError::invalid("Enter the website address first."))?;
    if !matches!(page_url.scheme(), "http" | "https") {
        return Err(AppError::invalid("Only websites have a site icon."));
    }
    let host = page_url.host_str().unwrap_or_default().trim_start_matches("www.").to_string();
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .map_err(|e| AppError::new("NETWORK", e.to_string()))?;

    let mut candidates = Vec::new();
    let mut base = page_url.clone();
    let mut page_read = false;
    match get(&client, &page_url, PAGE_CAP, true).await {
        // A consent wall or sign-in page on another site: its icon (a cookie,
        // a padlock) is not this site's.
        Ok((final_url, _)) if !same_site(&final_url, &page_url) => {
            eprintln!("[nativy] site icon: {page_url} led to {final_url}; using the site's own files instead.");
        }
        Ok((final_url, body)) => {
            page_read = true;
            base = final_url;
            let html = String::from_utf8_lossy(&body);
            for attrs in tags(&html, "link") {
                let rel = attr(&attrs, "rel").unwrap_or_default().to_ascii_lowercase();
                let Some(href) = attr(&attrs, "href").map(|h| decode_entities(&h)) else { continue };
                if rel.split_whitespace().any(|r| r == "manifest") {
                    if let Some(url) = resolve(&base, &href) {
                        candidates.extend(manifest_icons(&client, &url).await);
                    }
                } else if let Some(declared) = link_size(&rel, &attrs, &href) {
                    candidates.push(Candidate { href, declared });
                }
            }
        }
        Err(e) => eprintln!("[nativy] site icon: could not load {page_url}: {e}"),
    }
    if !page_read {
        // Without the page, try where manifests usually are.
        for path in ["/manifest.json", "/site.webmanifest"] {
            if let Ok(url) = page_url.join(path) {
                candidates.extend(manifest_icons(&client, &url).await);
            }
        }
    }
    // Where browsers look by convention, on the address the user gave.
    for (path, declared) in [("/apple-touch-icon.png", 180), ("/favicon.ico", 1)] {
        if let Ok(url) = page_url.join(path) {
            candidates.push(Candidate { href: url.into(), declared });
        }
    }
    candidates.sort_by_key(|c| std::cmp::Reverse(c.declared));

    let mut best: Option<(u32, Icon)> = None;
    let mut seen = Vec::<String>::new();
    for c in candidates {
        let Some(url) = resolve(&base, &c.href) else { continue };
        let key = url.to_string();
        if seen.contains(&key) {
            continue;
        }
        if seen.len() >= MAX_DOWNLOADS {
            break;
        }
        seen.push(key);
        let bytes = if url.scheme() == "data" {
            data_url_bytes(url.as_str())
        } else {
            get(&client, &url, ICON_CAP, false).await.ok().map(|(_, b)| b)
        };
        let Some(icon) = bytes.and_then(sniff) else { continue };
        let score = icon.size.unwrap_or(if icon.ext == "svg" { SCALABLE } else { 64 });
        if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
            best = Some((score, icon));
        }
        if score >= GOOD_ENOUGH {
            break;
        }
    }

    let Some((_, icon)) = best else {
        return Err(AppError::new("NO_SITE_ICON", format!("{host} doesn't offer an icon Nativy can use.")));
    };
    std::fs::create_dir_all(dest_dir)?;
    remove_stale(dest_dir);
    let path = dest_dir.join(format!("site-{}.{}", util::now_ms(), icon.ext));
    util::atomic_write(&path, &icon.bytes)?;
    Ok(SiteIcon { path: path.to_string_lossy().into_owned(), size: icon.size.filter(|_| icon.ext != "svg"), host })
}

/// GET with a size cap. `truncate` keeps the start of a larger body (a
/// page's `<head>`) instead of failing.
async fn get(client: &reqwest::Client, url: &Url, cap: usize, truncate: bool) -> Result<(Url, Vec<u8>), String> {
    let mut resp = client.get(url.clone()).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    if !truncate && resp.content_length().is_some_and(|n| n as usize > cap) {
        return Err("too large".into());
    }
    let final_url = resp.url().clone();
    let mut body = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
        if body.len() + chunk.len() > cap {
            if truncate {
                body.extend_from_slice(&chunk[..cap - body.len()]);
                break;
            }
            return Err("too large".into());
        }
        body.extend_from_slice(&chunk);
    }
    Ok((final_url, body))
}

/// Icons declared in a web app manifest. Monochrome icons are skipped;
/// maskable ones (padded for cropping) only win when they are larger.
async fn manifest_icons(client: &reqwest::Client, url: &Url) -> Vec<Candidate> {
    let Ok((final_url, body)) = get(client, url, MANIFEST_CAP, false).await else { return vec![] };
    let Ok(json) = serde_json::from_slice::<serde_json::Value>(&body) else { return vec![] };
    let Some(icons) = json.get("icons").and_then(|i| i.as_array()) else { return vec![] };
    icons
        .iter()
        .filter_map(|icon| {
            let src = icon.get("src")?.as_str()?;
            let purpose = icon.get("purpose").and_then(|p| p.as_str()).unwrap_or("any").to_ascii_lowercase();
            if !purpose.split_whitespace().any(|p| p == "any" || p == "maskable") {
                return None;
            }
            let kind = icon.get("type").and_then(|t| t.as_str()).unwrap_or_default();
            let mut declared = declared_size(icon.get("sizes").and_then(|s| s.as_str()).unwrap_or_default(), kind, src)
                .unwrap_or(48);
            if !purpose.split_whitespace().any(|p| p == "any") {
                declared = declared.saturating_sub(1);
            }
            // Resolved against the manifest, as browsers do.
            let href = final_url.join(src).ok()?.to_string();
            Some(Candidate { href, declared })
        })
        .collect()
}

/// The claimed size of a `<link>` icon, or `None` if the link is no icon.
fn link_size(rel: &str, attrs: &[(String, String)], href: &str) -> Option<u32> {
    let rels: Vec<&str> = rel.split_whitespace().collect();
    let kind = attr(attrs, "type").unwrap_or_default();
    let sizes = attr(attrs, "sizes").unwrap_or_default();
    let declared = declared_size(&sizes, &kind, href);
    if rels.iter().any(|r| r.starts_with("apple-touch-icon")) {
        Some(declared.unwrap_or(180))
    } else if rels.contains(&"fluid-icon") {
        Some(declared.unwrap_or(512))
    } else if rels.contains(&"icon") {
        Some(declared.unwrap_or(32))
    } else {
        None
    }
}

/// From a `sizes` value ("192x192", "16x16 32x32", "any") or an SVG type.
fn declared_size(sizes: &str, kind: &str, href: &str) -> Option<u32> {
    let svg = kind.contains("svg") || href.split(['?', '#']).next().unwrap_or_default().to_ascii_lowercase().ends_with(".svg");
    if svg || sizes.trim().eq_ignore_ascii_case("any") {
        return Some(SCALABLE);
    }
    sizes
        .split_whitespace()
        .filter_map(|s| s.to_ascii_lowercase().split('x').next().and_then(|w| w.parse::<u32>().ok()))
        .max()
}

/// What a packaged app's address does when Nativy asks for it, without
/// cookies, as it builds the app.
#[derive(Debug, Default, PartialEq)]
pub struct Landing {
    /// The address the app should open, when the address redirects to the
    /// same host with or without `www.`, or from http to https: the address
    /// with that scheme and host. Pake lets only pages on the exact origin of
    /// the app's address use the app's functions (closing with Ctrl+W, zoom,
    /// dragging a frameless window, downloads), so an app built with
    /// "twitch.tv" that lands on "www.twitch.tv" lost all of them. Other
    /// redirects, such as to a sign-in or consent page, are not followed.
    pub address: Option<String>,
    /// Where the address permanently redirects (301 or 308), when the app's
    /// runtime would not trust that site by itself: it trusts it too, with
    /// every name under its registrable domain (the runtime's `moved_to`). "app.example.com" moved for good to
    /// "portal.example.net", where all the app's pages are. Only redirects at
    /// the start of the chain count: a temporary one, to a sign-in page or a
    /// session's address, is the site's moment, not its new address.
    pub moved_to: Option<String>,
}

/// How many redirects Nativy follows from an app's address.
const MAX_REDIRECTS: usize = 5;

/// `Landing::default()` when there is no such redirect or the site can't be
/// reached.
pub async fn landing(page: &str) -> Landing {
    util::ensure_tls_provider();
    let Ok(page_url) = Url::parse(page) else { return Landing::default() };
    if !matches!(page_url.scheme(), "http" | "https") {
        return Landing::default();
    }
    let Ok(client) = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(6))
        // Followed here, one at a time, to see which of them are permanent.
        .redirect(reqwest::redirect::Policy::none())
        .build()
    else {
        return Landing::default();
    };
    let mut hops = Vec::new();
    let mut current = page_url.clone();
    let mut complete = false;
    while hops.len() <= MAX_REDIRECTS {
        let Ok(resp) = client.get(current.clone()).send().await else { break };
        let status = resp.status();
        let next = status
            .is_redirection()
            .then(|| resp.headers().get(reqwest::header::LOCATION))
            .flatten()
            .and_then(|location| location.to_str().ok())
            .and_then(|location| current.join(location).ok());
        drop(resp);
        match next {
            Some(next) => {
                hops.push((status.as_u16(), next.clone()));
                current = next;
            }
            None => {
                complete = true;
                break;
            }
        }
    }
    chain_landing(&page_url, &hops, complete)
}

/// `Landing` of the redirects `hops` (each a status and the address it sent
/// to) from `page`. `complete` says the last address answered without one:
/// a chain cut short by an error or too many hops has no landing address,
/// though its permanent start still counts.
fn chain_landing(page: &Url, hops: &[(u16, Url)], complete: bool) -> Landing {
    let landed = hops.last().map_or(page, |(_, url)| url);
    let address = if complete { adopt_redirect(page, landed).map(|u| u.to_string()) } else { None };
    let moved_to = hops
        .iter()
        .take_while(|(status, _)| matches!(status, 301 | 308))
        .last()
        .map(|(_, url)| url)
        .filter(|url| matches!(url.scheme(), "http" | "https") && !trusted_with(page, url))
        .map(|url| url.to_string());
    Landing { address, moved_to }
}

/// Whether the runtime, trusting `page`'s site, already trusts `url`: the same
/// host without `www.` or a name under it, on the same port, by the same
/// scheme or https for http.
fn trusted_with(page: &Url, url: &Url) -> bool {
    let (Some(from), Some(to)) = (page.host_str(), url.host_str()) else { return false };
    let from = from.to_ascii_lowercase();
    let site = from.strip_prefix("www.").unwrap_or(&from);
    let to = to.to_ascii_lowercase();
    let host_ok = to == site || to.ends_with(&format!(".{site}"));
    let scheme_ok = page.scheme() == url.scheme() || (page.scheme() == "http" && url.scheme() == "https");
    host_ok && scheme_ok && page.port() == url.port()
}

/// `page` moved to `landed`'s scheme and host, if `landed` is the same host
/// give or take `www.` and the same scheme or http to https; else `None`.
fn adopt_redirect(page: &Url, landed: &Url) -> Option<Url> {
    let (from, to) = (page.host_str()?, landed.host_str()?);
    let bare = |h: &str| h.strip_prefix("www.").unwrap_or(h).to_ascii_lowercase();
    let scheme_ok = page.scheme() == landed.scheme() || (page.scheme() == "http" && landed.scheme() == "https");
    if bare(from) != bare(to) || !scheme_ok || page.port() != landed.port() {
        return None;
    }
    if page.scheme() == landed.scheme() && from.eq_ignore_ascii_case(to) {
        return None;
    }
    let mut moved = page.clone();
    moved.set_scheme(landed.scheme()).ok()?;
    moved.set_host(Some(to)).ok()?;
    Some(moved)
}

/// Whether two addresses belong to the same site: "www.tweakers.net" and
/// "tweakers.net" do, "myprivacy.dpgmedia.nl" doesn't. Without the public
/// suffix list, a common second level under a country code (co.uk, com.au)
/// counts as part of the suffix.
pub(crate) fn same_site(a: &Url, b: &Url) -> bool {
    fn site(url: &Url) -> String {
        let host = url.host_str().unwrap_or_default().trim_end_matches('.').to_ascii_lowercase();
        if host.parse::<std::net::IpAddr>().is_ok() || host.starts_with('[') {
            return host;
        }
        let labels: Vec<&str> = host.split('.').collect();
        let n = labels.len();
        let country_second_level = n >= 3
            && labels[n - 1].len() == 2
            && ["co", "com", "net", "org", "gov", "edu", "ac", "or", "ne", "go"].contains(&labels[n - 2]);
        let keep = if country_second_level { 3 } else { 2 };
        labels[n.saturating_sub(keep)..].join(".")
    }
    site(a) == site(b)
}

fn resolve(base: &Url, href: &str) -> Option<Url> {
    let url = base.join(href.trim()).ok()?;
    matches!(url.scheme(), "http" | "https" | "data").then_some(url)
}

struct Icon {
    bytes: Vec<u8>,
    ext: &'static str,
    size: Option<u32>,
}

/// Recognise an image by its first bytes (servers often send the wrong
/// type, or an HTML error page), and read its size where that is cheap.
fn sniff(bytes: Vec<u8>) -> Option<Icon> {
    if bytes.len() < 64 {
        return None;
    }
    let (ext, size) = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.len() >= 24 {
        let w = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
        let h = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
        ("png", Some(w.min(h)))
    } else if bytes.starts_with(&[0, 0, 1, 0]) {
        let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
        let size = (0..count)
            .filter_map(|i| bytes.get(6 + i * 16).map(|&w| if w == 0 { 256 } else { w as u32 }))
            .max()?;
        ("ico", Some(size))
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        ("jpg", None)
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        ("webp", None)
    } else {
        let head = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]).to_ascii_lowercase();
        if head.contains("<svg") && !head.contains("<html") {
            ("svg", None)
        } else {
            return None;
        }
    };
    if size.is_some_and(|s| s < 16) {
        return None;
    }
    Some(Icon { bytes, ext, size })
}

/// Attributes of every `<name …>` tag. Enough HTML parsing for `<link>`
/// tags, which are flat and appear in the head.
fn tags(html: &str, name: &str) -> Vec<Vec<(String, String)>> {
    let lower = html.to_ascii_lowercase();
    let open = format!("<{name}");
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = lower[from..].find(&open) {
        let start = from + i + open.len();
        from = start;
        // `<linkfoo` is another tag.
        if !lower[start..].starts_with(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>') {
            continue;
        }
        let Some(end) = html[start..].find('>') else { break };
        out.push(attributes(&html[start..start + end]));
        from = start + end;
    }
    out
}

fn attributes(s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut chars = s.char_indices().peekable();
    while let Some(&(i, c)) = chars.peek() {
        if c.is_ascii_whitespace() || c == '/' {
            chars.next();
            continue;
        }
        let mut end = i;
        while let Some(&(j, c)) = chars.peek() {
            if c.is_ascii_whitespace() || c == '=' || c == '/' {
                break;
            }
            end = j + c.len_utf8();
            chars.next();
        }
        let name = s[i..end].to_ascii_lowercase();
        while chars.peek().is_some_and(|&(_, c)| c.is_ascii_whitespace()) {
            chars.next();
        }
        let mut value = String::new();
        if chars.peek().is_some_and(|&(_, c)| c == '=') {
            chars.next();
            while chars.peek().is_some_and(|&(_, c)| c.is_ascii_whitespace()) {
                chars.next();
            }
            match chars.peek().map(|&(_, c)| c) {
                Some(q @ ('"' | '\'')) => {
                    chars.next();
                    for (_, c) in chars.by_ref() {
                        if c == q {
                            break;
                        }
                        value.push(c);
                    }
                }
                _ => {
                    while let Some(&(_, c)) = chars.peek() {
                        if c.is_ascii_whitespace() {
                            break;
                        }
                        value.push(c);
                        chars.next();
                    }
                }
            }
        }
        if !name.is_empty() {
            out.push((name, value));
        }
    }
    out
}

fn attr(attrs: &[(String, String)], name: &str) -> Option<String> {
    attrs.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone())
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&").replace("&#38;", "&").replace("&#x2F;", "/").replace("&#47;", "/")
}

/// The bytes of a base64 `data:image/…` URL.
fn data_url_bytes(url: &str) -> Option<Vec<u8>> {
    let (meta, data) = url.strip_prefix("data:")?.split_once(',')?;
    if !meta.starts_with("image/") {
        return None;
    }
    if meta.ends_with(";base64") {
        util::base64_decode(data)
    } else {
        Some(data.as_bytes().to_vec())
    }
}

/// Fetched icons not saved with an app within a day are left-overs.
fn remove_stale(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let day = Duration::from_secs(24 * 60 * 60);
    for e in entries.flatten() {
        let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > day);
        if old {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_icon_links_in_any_style() {
        let html = r#"<head><LINK REL="shortcut icon" href='/fav.ico'>
            <link rel=apple-touch-icon href="/apple.png" />
            <link rel="icon" type="image/png" sizes="16x16 192x192" href="/i.png?a=1&amp;b=2">
            <link rel="mask-icon" href="/mask.svg"><link rel="stylesheet" href="/s.css">
            <linkfoo rel="icon" href="/nope.png"><link rel="manifest" href="/m.json"></head>"#;
        let links: Vec<_> = tags(html, "link")
            .into_iter()
            .filter_map(|a| {
                let rel = attr(&a, "rel")?.to_ascii_lowercase();
                let href = decode_entities(&attr(&a, "href")?);
                link_size(&rel, &a, &href).map(|s| (href, s))
            })
            .collect();
        assert_eq!(
            links,
            vec![("/fav.ico".to_string(), 32), ("/apple.png".to_string(), 180), ("/i.png?a=1&b=2".to_string(), 192)]
        );
    }

    #[test]
    fn declared_sizes() {
        assert_eq!(declared_size("any", "", "/x.png"), Some(SCALABLE));
        assert_eq!(declared_size("", "image/svg+xml", "/x"), Some(SCALABLE));
        assert_eq!(declared_size("", "", "/logo.svg?v=2"), Some(SCALABLE));
        assert_eq!(declared_size("48x48 512X512", "", "/x.png"), Some(512));
        assert_eq!(declared_size("", "", "/x.png"), None);
    }

    #[test]
    fn sniffs_images_and_rejects_pages() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend_from_slice(&192u32.to_be_bytes());
        png.extend_from_slice(&192u32.to_be_bytes());
        png.resize(100, 0);
        let icon = sniff(png).unwrap();
        assert_eq!((icon.ext, icon.size), ("png", Some(192)));

        let mut ico = vec![0, 0, 1, 0, 2, 0];
        ico.extend_from_slice(&[32; 16]);
        ico.extend_from_slice(&[0; 16]); // width 0 means 256
        ico.resize(100, 0);
        let icon = sniff(ico).unwrap();
        assert_eq!((icon.ext, icon.size), ("ico", Some(256)));

        let svg = format!("<?xml version=\"1.0\"?><svg xmlns=\"http://www.w3.org/2000/svg\">{}</svg>", " ".repeat(64));
        assert_eq!(sniff(svg.into_bytes()).unwrap().ext, "svg");
        let page = format!("<!doctype html><html><body><svg></svg>{}</body></html>", " ".repeat(64));
        assert!(sniff(page.into_bytes()).is_none());
    }

    /// Needs network access: cargo test live_site_icons -- --ignored --nocapture
    #[test]
    #[ignore = "fetches icons from real websites"]
    fn live_site_icons() {
        let dir = std::env::temp_dir().join(format!("nativy-site-icons-{}", util::now_ms()));
        for site in ["https://www.youtube.com/", "https://github.com/", "https://www.wikipedia.org/", "https://tweakers.net/", "https://example.com/"] {
            match tauri::async_runtime::block_on(fetch(site, &dir)) {
                Ok(icon) => println!("{site}: {} {:?} from {}", icon.path, icon.size, icon.host),
                Err(e) => println!("{site}: {} ({})", e.message, e.code),
            }
        }
    }

    #[test]
    fn adopts_only_www_and_https_redirects() {
        let moved = |a: &str, b: &str| adopt_redirect(&Url::parse(a).unwrap(), &Url::parse(b).unwrap()).map(|u| u.to_string());
        assert_eq!(moved("https://twitch.tv/", "https://www.twitch.tv/"), Some("https://www.twitch.tv/".into()));
        assert_eq!(moved("https://www.example.com/app?x=1", "https://example.com/"), Some("https://example.com/app?x=1".into()));
        assert_eq!(moved("http://example.com/", "https://www.example.com/"), Some("https://www.example.com/".into()));
        // Already there, or somewhere else: keep the address.
        assert_eq!(moved("https://www.twitch.tv/", "https://www.twitch.tv/directory"), None);
        assert_eq!(moved("https://mail.google.com/", "https://accounts.google.com/signin"), None);
        assert_eq!(moved("https://example.com/", "https://consent.example.com/"), None);
        assert_eq!(moved("https://example.com/", "http://www.example.com/"), None);
        assert_eq!(moved("https://example.com:8443/", "https://www.example.com/"), None);
    }

    #[test]
    fn a_permanent_move_to_another_site_is_trusted() {
        let u = |s: &str| Url::parse(s).unwrap();
        let page = u("https://app.example.com/");
        let portal = u("https://portal.example.net/?t=1");
        let signin = u("https://account.example.net/signin?returnUrl=x");
        // As the site answers: 308 to the portal, then 302 and 303 to sign in.
        let chain = [(308, portal.clone()), (302, signin.clone()), (303, signin.clone())];
        let landing = chain_landing(&page, &chain, true);
        assert_eq!(landing.moved_to.as_deref(), Some("https://portal.example.net/?t=1"));
        assert_eq!(landing.address, None);
        // Cut short after the move: the move still counts.
        assert_eq!(chain_landing(&page, &chain[..1], false).moved_to, landing.moved_to);
        // Permanent moves in a row: the last one.
        let twice = [(301, u("https://example.net/")), (308, portal.clone())];
        assert_eq!(chain_landing(&page, &twice, true).moved_to, landing.moved_to);

        // A temporary redirect first: a sign-in or a session, not a new address.
        for status in [302, 303, 307] {
            assert_eq!(chain_landing(&page, &[(status, portal.clone())], true), Landing::default());
        }
        // A permanent move the runtime trusts anyway: nothing to add.
        for (from, to) in [
            ("https://twitch.tv/", "https://www.twitch.tv/"),
            ("https://www.example.com/", "https://example.com/"),
            ("http://example.com/", "https://example.com/"),
            ("https://example.com/", "https://app.example.com/"),
        ] {
            assert_eq!(chain_landing(&u(from), &[(301, u(to))], true).moved_to, None, "{from} -> {to}");
        }
        // The parent domain, a sibling, http from https or another port is another site.
        for (from, to) in [
            ("https://app.example.com/", "https://example.com/"),
            ("https://a.example.com/", "https://b.example.com/"),
            ("https://example.com/", "http://example.com/"),
            ("https://example.com/", "https://example.com:8443/"),
        ] {
            assert_eq!(chain_landing(&u(from), &[(301, u(to))], true).moved_to.as_deref(), Some(to), "{from} -> {to}");
        }
        // No redirect, or no answer.
        assert_eq!(chain_landing(&page, &[], true), Landing::default());
        assert_eq!(chain_landing(&page, &[], false), Landing::default());
    }

    #[test]
    fn a_www_or_https_redirect_needs_the_whole_chain() {
        let u = |s: &str| Url::parse(s).unwrap();
        let chain = [(301, u("https://www.twitch.tv/"))];
        assert_eq!(chain_landing(&u("https://twitch.tv/"), &chain, true).address.as_deref(), Some("https://www.twitch.tv/"));
        assert_eq!(chain_landing(&u("https://twitch.tv/"), &chain, false).address, None);
    }

    #[test]
    fn same_site_ignores_subdomains_only() {
        let u = |s: &str| Url::parse(s).unwrap();
        assert!(same_site(&u("https://www.tweakers.net/"), &u("https://tweakers.net/x")));
        assert!(!same_site(&u("https://myprivacy.dpgmedia.nl/consent"), &u("https://tweakers.net/")));
        assert!(same_site(&u("https://news.bbc.co.uk/"), &u("https://www.bbc.co.uk/")));
        assert!(!same_site(&u("https://bbc.co.uk/"), &u("https://itv.co.uk/")));
        assert!(same_site(&u("https://www.nos.nl/"), &u("https://nos.nl/")));
        assert!(same_site(&u("http://127.0.0.1:8080/"), &u("http://127.0.0.1/")));
    }

    #[test]
    fn data_urls() {
        assert_eq!(data_url_bytes("data:image/png;base64,aGk="), Some(b"hi".to_vec()));
        assert_eq!(data_url_bytes("data:text/html;base64,aGk="), None);
    }
}
