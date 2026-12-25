//! The preview's server: the files of one folder, over HTTP, at
//! `127.0.0.1` alone.
//!
//! This is the one place the binary opens a socket, and it only listens
//! on the loopback address, so nothing beyond this computer reaches it and
//! it reaches nothing (decision #981). It answers `GET` and `HEAD` with a
//! file of the folder, `index.html` for a folder, and a page at its address
//! without `.html`, and nothing else: no file outside the folder, and no
//! listing. A 404 names the page the request most likely meant.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use super::{PORT, PreviewError};

/// The longest a request's head may be.
const MAX_HEAD: usize = 16 * 1024;

/// How long a connection may take to send its request.
const READ_TIMEOUT: Duration = Duration::from_secs(10);

/// A folder served at a port of `127.0.0.1`.
pub struct Server {
    listener: TcpListener,
    folder: PathBuf,
}

impl Server {
    /// Listens at `port` of `127.0.0.1`; without one, at [`PORT`], or at a
    /// port the system picks when that one's taken.
    ///
    /// # Errors
    ///
    /// The port can't be listened on.
    pub fn bind(folder: PathBuf, port: Option<u16>) -> Result<Server, PreviewError> {
        let at = |port| SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let listener = match port {
            Some(port) => TcpListener::bind(at(port)),
            None => TcpListener::bind(at(PORT)).or_else(|_| TcpListener::bind(at(0))),
        }
        .map_err(|e| PreviewError::Listen {
            address: at(port.unwrap_or(PORT)).to_string(),
            message: e.to_string(),
        })?;
        Ok(Server { listener, folder })
    }

    /// The address it's served at, as a browser opens it:
    /// `http://127.0.0.1:4880/`.
    pub fn address(&self) -> String {
        match self.listener.local_addr() {
            Ok(at) => format!("http://{at}/"),
            Err(_) => format!("http://{}:{PORT}/", Ipv4Addr::LOCALHOST),
        }
    }

    /// Answers requests on a thread of its own, each connection on one of
    /// its own, for as long as the process runs.
    pub fn spawn(self) {
        thread::spawn(move || {
            let port = self.listener.local_addr().map_or(PORT, |at| at.port());
            for stream in self.listener.incoming().flatten() {
                let folder = self.folder.clone();
                thread::spawn(move || answer(stream, port, &folder));
            }
        });
    }
}

/// Reads one request from `stream` and answers it from `folder`. A
/// connection that breaks off is let go.
fn answer(stream: TcpStream, port: u16, folder: &Path) {
    let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
    let Ok(read) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(read).take(MAX_HEAD as u64);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() {
        return;
    }
    // The rest of the head: of its fields, only `Host` matters.
    let mut host = None;
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) if line == "\r\n" || line == "\n" => break,
            Ok(_) => {
                if let Some((name, value)) = line.split_once(':')
                    && name.trim().eq_ignore_ascii_case("host")
                {
                    host = Some(value.trim().to_owned());
                }
            }
        }
    }
    let response = respond(&request_line, host.as_deref(), port, folder);
    let mut stream = stream;
    let _ = stream.write_all(&response);
    let _ = stream.flush();
}

/// The whole response to `request_line`, `GET /guide/ HTTP/1.1`, with the
/// request's `Host`, from `folder`, served at `port`.
///
/// A request whose `Host` isn't this server's own address, `127.0.0.1` or
/// `localhost` with its port, is refused: a page elsewhere that points a
/// name of its own at 127.0.0.1 (DNS rebinding) can't read the preview.
fn respond(request_line: &str, host: Option<&str>, port: u16, folder: &Path) -> Vec<u8> {
    if !host.is_some_and(|host| is_own(host, port)) {
        return status(
            403,
            "Forbidden",
            "The preview answers only at its own address, 127.0.0.1 or localhost with its port.",
        );
    }
    let mut words = request_line.split_whitespace();
    let (Some(method), Some(target)) = (words.next(), words.next()) else {
        return status(
            400,
            "Bad Request",
            "The request isn't one this server reads.",
        );
    };
    let head_only = match method {
        "GET" => false,
        "HEAD" => true,
        _ => return status(405, "Method Not Allowed", "The preview is only read."),
    };
    let path = target.split(['?', '#']).next().unwrap_or_default();
    let Some(segments) = segments(path) else {
        return not_found(path, folder);
    };
    let rel: PathBuf = segments.iter().collect();
    let mut file = folder.join(&rel);
    // Outside FileSystem: the preview's own output, which `ascribe preview`
    // just wrote, not a project file. Nothing on the way to the file is a
    // link: the folder is written beside a manifest a repository can commit,
    // and a committed link in it would serve any file on the machine.
    if ascribe_resolve::link_on_the_way(folder, &rel).is_some() {
        return not_found(path, folder);
    }
    // Outside FileSystem: as above. A name in another case than the file's
    // is no file, as on the published site, even where the file system
    // would find it.
    let found = std::fs::metadata(&file)
        .ok()
        .filter(|_| exact_case(folder, &rel));
    if found.as_ref().is_some_and(std::fs::Metadata::is_dir) {
        if !path.ends_with('/') {
            return redirect(&format!("/{}/", raw_segments(path).join("/")));
        }
        file.push("index.html");
    } else if found.is_none()
        && let Some(page) = as_page(folder, &rel)
    {
        // A page's address without `.html`: `/change` is `change.html`,
        // served there, since its relative links lead from the same folder
        // either way. `/change/` would lead them from a folder that isn't
        // there, so it's sent to `/change.html`.
        if path.ends_with('/') {
            return redirect(&format!("/{}.html", raw_segments(path).join("/")));
        }
        file = page;
    }
    let exact = file
        .strip_prefix(folder)
        .is_ok_and(|rel| exact_case(folder, rel));
    // Outside FileSystem: as above.
    let (true, Ok(body)) = (exact, std::fs::read(&file)) else {
        return not_found(path, folder);
    };
    let mut out = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        content_type(&file),
        body.len()
    )
    .into_bytes();
    if !head_only {
        out.extend(body);
    }
    out
}

/// A request's path cut into its segments as written, still `%`-encoded,
/// so `//x` leads to `/x/`, never to another host.
fn raw_segments(path: &str) -> Vec<&str> {
    path.split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .collect()
}

/// The page `rel` names without its `.html`: `change` for `change.html`,
/// when that's a file of `folder` with no link on the way to it.
fn as_page(folder: &Path, rel: &Path) -> Option<PathBuf> {
    let name = rel.file_name()?.to_str()?;
    let rel = rel.with_file_name(format!("{name}.html"));
    if ascribe_resolve::link_on_the_way(folder, &rel).is_some() {
        return None;
    }
    let page = folder.join(rel);
    // Outside FileSystem: the preview's own output, as in `respond`.
    std::fs::metadata(&page)
        .is_ok_and(|m| m.is_file())
        .then_some(page)
}

/// Whether each name of `rel` is in `folder` in the case it's written:
/// `Change.html` isn't `change.html`, though a file system that ignores
/// case, as Windows's and macOS's do by default, opens one for the other.
fn exact_case(folder: &Path, rel: &Path) -> bool {
    let mut dir = folder.to_owned();
    for name in rel.components() {
        let name = name.as_os_str();
        // Outside FileSystem: the preview's own output, as in `respond`.
        let Ok(mut entries) = std::fs::read_dir(&dir) else {
            return false;
        };
        if !entries.any(|e| e.is_ok_and(|e| e.file_name() == name)) {
            return false;
        }
        dir.push(name);
    }
    true
}

/// The most pages a 404 looks through for the one a request meant.
const MOST_PAGES: usize = 20_000;

/// A 404 for `path`, naming the page of `folder` it most likely meant, as
/// a link, when one is close enough.
fn not_found(path: &str, folder: &Path) -> Vec<u8> {
    let wanted = segments(path).map(|s| page_key(&s.join("/")));
    let closest = wanted.and_then(|wanted| closest_page(&wanted, &pages(folder)));
    let said = escape(path);
    let body = match closest {
        Some(page) => {
            let address = escape(&page_address(&page));
            format!(
                "<!doctype html>\n<meta charset=\"utf-8\">\n<title>Not found</title>\n<p>No page of the preview is at <code>{said}</code>. The closest is <a href=\"{address}\">{address}</a>.</p>\n"
            )
        }
        None => format!(
            "<!doctype html>\n<meta charset=\"utf-8\">\n<title>Not found</title>\n<p>No page of the preview is at <code>{said}</code>.</p>\n"
        ),
    };
    format!(
        "HTTP/1.1 404 Not Found\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

/// The pages of `folder`, each its path from the folder with `/`, such as
/// `guide/index.html`, in order; none through a link.
fn pages(folder: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut folders = vec![(folder.to_owned(), String::new())];
    while let Some((dir, prefix)) = folders.pop() {
        // Outside FileSystem: the preview's own output, as in `respond`.
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            // The entry's own type: a link is neither a file nor a folder.
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let rel = format!("{prefix}{name}");
            if kind.is_dir() {
                folders.push((entry.path(), format!("{rel}/")));
            } else if kind.is_file() && name.ends_with(".html") {
                out.push(rel);
                if out.len() >= MOST_PAGES {
                    out.sort();
                    return out;
                }
            }
        }
    }
    out.sort();
    out
}

/// What a page or a request is compared by: its path without `.html`, or
/// a folder's without `index`, so `guide/index.html`, `/guide/`, and
/// `/guide` are all `guide`.
fn page_key(path: &str) -> String {
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".html").unwrap_or(path);
    let path = match path.strip_suffix("index") {
        Some(folder) if folder.is_empty() || folder.ends_with('/') => folder,
        _ => path,
    };
    path.trim_end_matches('/').to_owned()
}

/// The page of `pages` closest to `wanted`, a [`page_key`]: by its whole
/// path, or by its last segment alone, for a page that moved; none within
/// a third of the longer name's characters.
fn closest_page(wanted: &str, pages: &[String]) -> Option<String> {
    let last = |key: &str| key.rsplit('/').next().unwrap_or_default().to_owned();
    let near = |a: &str, b: &str| {
        let longer = a.chars().count().max(b.chars().count());
        ascribe_model::edit_distance_within(a, b, longer / 3).filter(|_| longer > 0)
    };
    pages
        .iter()
        .filter_map(|page| {
            let key = page_key(page);
            let whole = near(wanted, &key);
            let moved = near(&last(wanted), &last(&key));
            let distance = whole.into_iter().chain(moved).min()?;
            Some((distance, page))
        })
        .min_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.len().cmp(&b.1.len())))
        .map(|(_, page)| page.clone())
}

/// The address a page is served at: `/guide/` for `guide/index.html`,
/// `/guide/a%20b.html` for `guide/a b.html`.
fn page_address(page: &str) -> String {
    let page = match page.strip_suffix("index.html") {
        Some(folder) if folder.is_empty() || folder.ends_with('/') => folder,
        _ => page,
    };
    let mut out = String::from("/");
    for byte in page.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/!$&'()*+,;=:@".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// `text` with the characters HTML gives a meaning written as references.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// Whether `host`, a request's `Host`, is this server's own address:
/// `127.0.0.1` or `localhost`, with `port`.
fn is_own(host: &str, port: u16) -> bool {
    let host = host.to_ascii_lowercase();
    [Ipv4Addr::LOCALHOST.to_string(), "localhost".to_owned()]
        .iter()
        .any(|name| host == format!("{name}:{port}"))
}

/// The segments of a request's path, each decoded; `None` for one that
/// leads out of the folder or can't be a file's name.
fn segments(path: &str) -> Option<Vec<String>> {
    let path = path.strip_prefix('/')?;
    let mut out = Vec::new();
    for raw in path.split('/') {
        let segment = decode(raw)?;
        match segment.as_str() {
            "" | "." => {}
            ".." => return None,
            s if s.contains(['/', '\\', '\0']) || s.contains(':') => return None,
            _ => out.push(segment),
        }
    }
    Some(out)
}

/// `%`-decodes a segment of a path; `None` when it isn't UTF-8 or a `%` has
/// no two hex digits after it.
fn decode(segment: &str) -> Option<String> {
    let bytes = segment.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let hex = segment.get(at + 1..at + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The media type of a file, by its extension.
fn content_type(file: &Path) -> &'static str {
    let extension = file
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    match extension.as_deref() {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("json") => "application/json",
        Some("txt" | "md") => "text/plain; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("avif") => "image/avif",
        Some("ico") => "image/x-icon",
        Some("pdf") => "application/pdf",
        Some("woff") => "font/woff",
        Some("woff2") => "font/woff2",
        Some("mp4") => "video/mp4",
        Some("webm") => "video/webm",
        _ => "application/octet-stream",
    }
}

/// A response with no file: its status and a line of text saying why.
fn status(code: u16, reason: &str, text: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}\n",
        text.len() + 1
    )
    .into_bytes()
}

/// A response that sends the browser to `to`, a folder's address with its
/// `/`, so the relative links in its `index.html` lead where they should.
fn redirect(to: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 301 Moved Permanently\r\nLocation: {to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    )
    .into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("guide")).unwrap();
        std::fs::write(dir.path().join("index.html"), "top").unwrap();
        std::fs::write(dir.path().join("guide/index.html"), "guide").unwrap();
        std::fs::write(dir.path().join("guide/a b.html"), "spaced").unwrap();
        std::fs::write(dir.path().join("change.html"), "change").unwrap();
        dir
    }

    fn text(response: &[u8]) -> String {
        String::from_utf8_lossy(response).into_owned()
    }

    /// The response to `request_line`, asked at the server's own address.
    fn ask(request_line: &str, dir: &Path) -> String {
        text(&respond(request_line, Some("127.0.0.1:4880"), 4880, dir))
    }

    #[test]
    fn only_a_request_for_its_own_address_is_answered() {
        let dir = folder();
        for host in ["127.0.0.1:4880", "localhost:4880", "LocalHost:4880"] {
            let response = text(&respond("GET / HTTP/1.1", Some(host), 4880, dir.path()));
            assert!(response.starts_with("HTTP/1.1 200 "), "{host}: {response}");
        }
        for host in [
            Some("evil.example:4880"),
            Some("127.0.0.1:4881"),
            Some("127.0.0.1"),
            Some("localhost.evil.example:4880"),
            None,
        ] {
            let response = text(&respond("GET / HTTP/1.1", host, 4880, dir.path()));
            assert!(
                response.starts_with("HTTP/1.1 403 "),
                "{host:?}: {response}"
            );
        }
    }

    #[test]
    fn a_file_is_answered_with_its_type() {
        let dir = folder();
        let response = ask("GET /guide/a%20b.html HTTP/1.1\r\n", dir.path());
        assert!(response.starts_with("HTTP/1.1 200 OK\r\n"), "{response}");
        assert!(response.contains("Content-Type: text/html; charset=utf-8\r\n"));
        assert!(response.ends_with("\r\n\r\nspaced"));
    }

    #[test]
    fn a_folder_is_its_index_and_its_address_ends_with_a_slash() {
        let dir = folder();
        assert!(ask("GET / HTTP/1.1", dir.path()).ends_with("top"));
        assert!(ask("GET /guide/?q=1 HTTP/1.1", dir.path()).ends_with("guide"));
        assert!(ask("GET /guide HTTP/1.1", dir.path()).contains("Location: /guide/\r\n"));
        assert!(ask("GET //guide HTTP/1.1", dir.path()).contains("Location: /guide/\r\n"));
    }

    #[test]
    fn a_page_is_served_at_its_address_without_html() {
        let dir = folder();
        let response = ask("GET /change HTTP/1.1", dir.path());
        assert!(response.starts_with("HTTP/1.1 200 OK\r\n"), "{response}");
        assert!(response.contains("Content-Type: text/html; charset=utf-8\r\n"));
        assert!(response.ends_with("\r\n\r\nchange"), "{response}");
        assert!(ask("GET /guide/a%20b?q=1 HTTP/1.1", dir.path()).ends_with("spaced"));
        assert!(ask("GET /change.html HTTP/1.1", dir.path()).ends_with("change"));
    }

    #[test]
    fn a_page_s_address_with_a_slash_is_sent_to_its_file() {
        let dir = folder();
        let response = ask("GET /change/ HTTP/1.1", dir.path());
        assert!(response.starts_with("HTTP/1.1 301 "), "{response}");
        assert!(
            response.contains("Location: /change.html\r\n"),
            "{response}"
        );
        let response = ask("GET //guide/a%20b/ HTTP/1.1", dir.path());
        assert!(
            response.contains("Location: /guide/a%20b.html\r\n"),
            "{response}"
        );
    }

    /// A name in another case than the file's is a 404 on every platform,
    /// as on the published site, though Windows's and macOS's file systems
    /// would open the file.
    #[test]
    fn a_name_in_another_case_is_not_found() {
        let dir = folder();
        for target in [
            "/Change.html",
            "/Change",
            "/Guide/",
            "/Guide/index.html",
            "/guide/A%20b.html",
        ] {
            let response = ask(&format!("GET {target} HTTP/1.1"), dir.path());
            assert!(
                response.starts_with("HTTP/1.1 404 "),
                "{target}: {response}"
            );
        }
        assert!(ask("GET /change HTTP/1.1", dir.path()).ends_with("change"));
        assert!(ask("GET /guide/a%20b.html HTTP/1.1", dir.path()).ends_with("spaced"));
    }

    /// A folder is served as before, even with a page of its name beside it.
    #[test]
    fn a_folder_wins_over_a_page_of_its_name() {
        let dir = folder();
        std::fs::write(dir.path().join("guide.html"), "beside").unwrap();
        assert!(ask("GET /guide HTTP/1.1", dir.path()).contains("Location: /guide/\r\n"));
        assert!(ask("GET /guide/ HTTP/1.1", dir.path()).ends_with("guide"));
        assert!(ask("GET /guide.html HTTP/1.1", dir.path()).ends_with("beside"));
    }

    #[test]
    fn a_404_names_the_closest_page() {
        let dir = folder();
        for (target, closest) in [
            ("/chnage", "/change.html"),
            ("/Change.html", "/change.html"),
            ("/guides/", "/guide/"),
            ("/guide/a%20bb", "/guide/a%20b.html"),
            ("/old/change", "/change.html"),
        ] {
            let response = ask(&format!("GET {target} HTTP/1.1"), dir.path());
            assert!(
                response.starts_with("HTTP/1.1 404 "),
                "{target}: {response}"
            );
            assert!(response.contains("Content-Type: text/html; charset=utf-8\r\n"));
            assert!(
                response.contains(&format!("<a href=\"{closest}\">{closest}</a>")),
                "{target}: {response}"
            );
        }
        let response = ask("GET /<nothing-like-it> HTTP/1.1", dir.path());
        assert!(response.starts_with("HTTP/1.1 404 "), "{response}");
        assert!(!response.contains("<a "), "{response}");
        assert!(
            response.contains("<code>/&lt;nothing-like-it&gt;</code>"),
            "{response}"
        );
    }

    #[test]
    fn head_has_no_body() {
        let dir = folder();
        let response = ask("HEAD / HTTP/1.1", dir.path());
        assert!(response.contains("Content-Length: 3\r\n"));
        assert!(response.ends_with("\r\n\r\n"));
    }

    #[test]
    fn nothing_outside_the_folder_is_answered() {
        let dir = folder();
        for target in [
            "/../secret",
            "/guide/%2e%2e/%2e%2e/x",
            "/a%2fb",
            "/%zz",
            "relative",
        ] {
            let response = ask(&format!("GET {target} HTTP/1.1"), dir.path());
            assert!(
                response.starts_with("HTTP/1.1 404 "),
                "{target}: {response}"
            );
        }
        let response = ask("POST / HTTP/1.1", dir.path());
        assert!(response.starts_with("HTTP/1.1 405 "));
    }

    /// A link in the folder, to a file or a folder outside it, isn't followed.
    #[cfg(unix)]
    #[test]
    fn nothing_through_a_link_is_answered() {
        let dir = folder();
        let outside = tempfile::tempdir().expect("a folder outside");
        std::fs::write(outside.path().join("secret.txt"), "outside's text")
            .expect("a file outside");
        std::os::unix::fs::symlink(
            outside.path().join("secret.txt"),
            dir.path().join("file-link"),
        )
        .expect("a link to a file");
        std::os::unix::fs::symlink(outside.path(), dir.path().join("dir-link"))
            .expect("a link to a folder");
        std::os::unix::fs::symlink(
            outside.path().join("secret.txt"),
            dir.path().join("page-link.html"),
        )
        .expect("a link to a file, named as a page");
        for target in [
            "/file-link",
            "/dir-link/secret.txt",
            "/dir-link/",
            "/dir-link/secret",
            "/page-link",
        ] {
            let response = ask(&format!("GET {target} HTTP/1.1"), dir.path());
            assert!(
                response.starts_with("HTTP/1.1 404 "),
                "{target}: {response}"
            );
            assert!(!response.contains("outside's text"), "{target}: {response}");
        }
    }
}
