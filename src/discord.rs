// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
//
// This file is part of KaltVox.
//
// KaltVox is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// KaltVox is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with KaltVox. If not, see <https://www.gnu.org/licenses/>.

//! Discord Rich Presence over the local IPC socket used by Discord and Vesktop.
//!
//! The application id is fixed. Discord rejects an unknown id and shows nothing.
//! Track art is not a local file Discord can read: the cover is published as an
//! external image URL, then referenced from the activity. Discord's client fetches
//! that URL itself. A host that answers `HEAD` with `Content-Length: 0` (catbox)
//! is stored as an empty asset and the activity draws a question mark.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const CLIENT_ID: &str = "1587790769245257742";

const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;
const OP_CLOSE: u32 = 2;
const OP_PING: u32 = 3;
const OP_PONG: u32 = 4;

/// What the player is doing, from the actor thread's point of view.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub enabled: bool,
    pub active: bool,
    pub paused: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub position_secs: f64,
    /// Stable id of the cover bytes. Empty when the track has no art. `"pending"`
    /// while the thumbnail is still being decoded.
    pub cover_key: String,
    pub cover_jpeg: Option<Arc<[u8]>>,
}

#[derive(Clone, Debug, PartialEq)]
struct Update {
    show: bool,
    paused: bool,
    title: String,
    state: String,
    cover_text: String,
    start_ms: Option<u64>,
    cover_key: String,
    cover_jpeg: Option<Arc<[u8]>>,
}

enum Cmd {
    Update(Update),
    Shutdown,
}

/// Background connection. Dropping it asks the thread to clear the status and exit.
pub struct Watch {
    tx: Sender<Cmd>,
    join: Option<JoinHandle<()>>,
    identity: String,
    start_ms: Option<u64>,
    last: Option<Update>,
}

impl Watch {
    pub fn spawn() -> Self {
        let (tx, rx) = mpsc::channel();
        let join =
            thread::Builder::new().name("kaltvox-discord".into()).spawn(move || worker(rx)).ok();
        Self {
            tx,
            join,
            identity: String::new(),
            start_ms: None,
            last: None,
        }
    }

    pub fn sync(&mut self, view: View) {
        let show = view.enabled && view.active && !view.title.is_empty();
        let state = presence_state(&view.artist, &view.album);
        let cover_text = if view.album.trim().is_empty() {
            view.artist.trim().to_string()
        } else {
            view.album.trim().to_string()
        };
        let identity = format!("{show}|{}|{}|{state}|{}", view.paused, view.title, view.cover_key);
        if identity != self.identity {
            self.identity = identity;
            self.start_ms = if show && !view.paused {
                Some(unix_ms().saturating_sub((view.position_secs.max(0.0) * 1000.0) as u64))
            } else {
                None
            };
        } else if show && !view.paused {
            if let Some(start) = self.start_ms {
                let expected = unix_ms().saturating_sub(start) as f64 / 1000.0;
                if (expected - view.position_secs).abs() > 2.0 {
                    self.start_ms = Some(
                        unix_ms().saturating_sub((view.position_secs.max(0.0) * 1000.0) as u64),
                    );
                } else {
                    return;
                }
            }
        } else {
            return;
        }

        let update = Update {
            show,
            paused: view.paused,
            title: view.title,
            state,
            cover_text,
            start_ms: self.start_ms,
            cover_key: view.cover_key,
            cover_jpeg: view.cover_jpeg,
        };
        if self.last.as_ref() == Some(&update) {
            return;
        }
        self.last = Some(update.clone());
        let _ = self.tx.send(Cmd::Update(update));
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.tx.send(Cmd::Shutdown);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

fn presence_state(artist: &str, album: &str) -> String {
    let artist = artist.trim();
    let album = album.trim();
    match (artist.is_empty(), album.is_empty()) {
        (true, true) => String::new(),
        (false, true) => artist.to_string(),
        (true, false) => album.to_string(),
        (false, false) => format!("{artist} — {album}"),
    }
}

fn unix_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn worker(rx: Receiver<Cmd>) {
    let mut session: Option<Session> = None;
    let mut current: Option<Update> = None;
    let mut covers = CoverBook::new();
    loop {
        let cmd = match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(cmd) => cmd,
            Err(RecvTimeoutError::Timeout) => {
                if let Some(update) = current.clone() {
                    session = apply(session, &update, &mut covers);
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => break,
        };
        match cmd {
            Cmd::Shutdown => {
                if let Some(mut session) = session.take() {
                    session.clear();
                }
                break;
            }
            Cmd::Update(update) => {
                current = Some(update);
                while let Ok(newer) = rx.try_recv() {
                    match newer {
                        Cmd::Shutdown => {
                            if let Some(mut session) = session.take() {
                                session.clear();
                            }
                            return;
                        }
                        Cmd::Update(update) => current = Some(update),
                    }
                }
                if let Some(update) = current.clone() {
                    session = apply(session, &update, &mut covers);
                }
            }
        }
    }
}

fn apply(session: Option<Session>, update: &Update, covers: &mut CoverBook) -> Option<Session> {
    if !update.show {
        if let Some(mut session) = session {
            session.clear();
        }
        return None;
    }
    let mut session = match session {
        Some(session) => session,
        None => Session::connect()?,
    };
    let image = match covers.cached(&update.cover_key) {
        Some(url) => Some(url),
        None => {
            update.cover_jpeg.as_deref().and_then(|jpeg| covers.publish(&update.cover_key, jpeg))
        }
    };
    if session.set_activity(update, image.as_deref()).is_err() {
        return None;
    }
    Some(session)
}

struct Session {
    stream: Stream,
    nonce: u64,
    listening_ok: bool,
}

enum Stream {
    #[cfg(unix)]
    Unix(std::os::unix::net::UnixStream),
    #[cfg(windows)]
    Win(std::fs::File),
}

impl Session {
    fn connect() -> Option<Self> {
        let stream = connect_any()?;
        let mut session = Self {
            stream,
            nonce: 1,
            listening_ok: true,
        };
        let hello = serde_json::json!({ "v": 1, "client_id": CLIENT_ID });
        session.write_op(OP_HANDSHAKE, &hello.to_string()).ok()?;
        let reply = session.read_frame().ok()?;
        if reply.0 == OP_CLOSE {
            return None;
        }
        Some(session)
    }

    fn set_activity(&mut self, update: &Update, image_url: Option<&str>) -> Result<(), ()> {
        self.send_activity(update, image_url, self.listening_ok)
    }

    fn send_activity(
        &mut self,
        update: &Update,
        image_url: Option<&str>,
        listening: bool,
    ) -> Result<(), ()> {
        let activity = activity_json(update, listening, image_url);
        let nonce = self.nonce.to_string();
        self.nonce = self.nonce.wrapping_add(1);
        let frame = serde_json::json!({
            "cmd": "SET_ACTIVITY",
            "args": { "pid": std::process::id(), "activity": activity },
            "nonce": nonce,
        });
        self.write_op(OP_FRAME, &frame.to_string())?;
        let body = self.read_reply()?;
        if reply_is_error(&body) {
            if listening && self.listening_ok {
                self.listening_ok = false;
                return self.send_activity(update, image_url, false);
            }
            if image_url.is_some() {
                return self.send_activity(update, None, listening);
            }
        }
        Ok(())
    }

    /// Read until the command reply. A ping can arrive while Discord is still
    /// fetching the cover; treating that ping as the reply leaves the real
    /// response in the socket and the next read falls out of step.
    fn read_reply(&mut self) -> Result<String, ()> {
        for _ in 0..8 {
            let (op, body) = self.read_frame()?;
            if op == OP_CLOSE {
                return Err(());
            }
            if op == OP_PING {
                let _ = self.write_op(OP_PONG, &body);
                continue;
            }
            return Ok(body);
        }
        Err(())
    }

    fn clear(&mut self) {
        let nonce = self.nonce.to_string();
        let frame = serde_json::json!({
            "cmd": "SET_ACTIVITY",
            "args": { "pid": std::process::id(), "activity": null },
            "nonce": nonce,
        });
        let _ = self.write_op(OP_FRAME, &frame.to_string());
    }

    fn write_op(&mut self, op: u32, body: &str) -> Result<(), ()> {
        let bytes = encode_frame(op, body.as_bytes());
        self.stream.write_all(&bytes)
    }

    fn read_frame(&mut self) -> Result<(u32, String), ()> {
        let mut header = [0u8; 8];
        self.stream.read_exact(&mut header)?;
        let op = u32::from_le_bytes(header[0..4].try_into().map_err(|_| ())?);
        let len = u32::from_le_bytes(header[4..8].try_into().map_err(|_| ())?) as usize;
        if len > 1024 * 1024 {
            return Err(());
        }
        let mut body = vec![0u8; len];
        self.stream.read_exact(&mut body)?;
        let text = String::from_utf8(body).map_err(|_| ())?;
        Ok((op, text))
    }
}

impl Stream {
    fn write_all(&mut self, bytes: &[u8]) -> Result<(), ()> {
        match self {
            #[cfg(unix)]
            Stream::Unix(stream) => stream.write_all(bytes).map_err(|_| ()),
            #[cfg(windows)]
            Stream::Win(file) => file.write_all(bytes).map_err(|_| ()),
        }
    }

    fn read_exact(&mut self, buf: &mut [u8]) -> Result<(), ()> {
        match self {
            #[cfg(unix)]
            Stream::Unix(stream) => stream.read_exact(buf).map_err(|_| ()),
            #[cfg(windows)]
            Stream::Win(file) => file.read_exact(buf).map_err(|_| ()),
        }
    }
}

fn connect_any() -> Option<Stream> {
    for path in ipc_paths() {
        #[cfg(unix)]
        if let Ok(stream) = std::os::unix::net::UnixStream::connect(&path) {
            // SET_ACTIVITY waits while the client proxies the cover URL.
            let _ = stream.set_read_timeout(Some(Duration::from_secs(12)));
            let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
            return Some(Stream::Unix(stream));
        }
        #[cfg(windows)]
        if let Ok(file) = std::fs::OpenOptions::new().read(true).write(true).open(&path) {
            return Some(Stream::Win(file));
        }
    }
    None
}

fn ipc_paths() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut push_dir = |dir: PathBuf| {
        for index in 0..10 {
            out.push(dir.join(format!("discord-ipc-{index}")));
        }
    };
    if let Ok(runtime) = std::env::var("XDG_RUNTIME_DIR") {
        let base = PathBuf::from(runtime);
        push_dir(base.clone());
        for flatpak in ["com.discordapp.Discord", "dev.vencord.Vesktop"] {
            push_dir(base.join("app").join(flatpak));
        }
        push_dir(base.join("snap.discord"));
    }
    if let Ok(tmpdir) = std::env::var("TMPDIR") {
        push_dir(PathBuf::from(tmpdir));
    }
    push_dir(PathBuf::from("/tmp"));
    #[cfg(windows)]
    {
        for index in 0..10 {
            out.push(PathBuf::from(format!(r"\\.\pipe\discord-ipc-{index}")));
        }
    }
    out
}

fn activity_json(update: &Update, listening: bool, image_url: Option<&str>) -> serde_json::Value {
    let mut activity = serde_json::json!({
        "name": "KaltVox",
        "type": if listening { 2 } else { 0 },
        "details": update.title,
    });
    if !update.state.is_empty() {
        activity["state"] = serde_json::Value::String(update.state.clone());
    }
    if let Some(start) = update.start_ms.filter(|_| !update.paused) {
        activity["timestamps"] = serde_json::json!({ "start": start });
    }
    if let Some(url) = image_url.filter(|url| url.starts_with("https://")) {
        let mut assets = serde_json::json!({ "large_image": url });
        if !update.cover_text.is_empty() {
            assets["large_text"] = serde_json::Value::String(update.cover_text.clone());
        }
        activity["assets"] = assets;
    }
    activity
}

struct CoverBook {
    urls: HashMap<String, String>,
    retry_after: HashMap<String, Instant>,
    agent: ureq::Agent,
}

impl CoverBook {
    fn new() -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(8))
            .timeout_read(Duration::from_secs(20))
            .timeout_write(Duration::from_secs(20))
            .build();
        Self {
            urls: HashMap::new(),
            retry_after: HashMap::new(),
            agent,
        }
    }

    fn cached(&self, key: &str) -> Option<String> {
        if key.is_empty() || key == "pending" {
            return None;
        }
        self.urls.get(key).cloned()
    }

    fn publish(&mut self, key: &str, jpeg: &[u8]) -> Option<String> {
        if key.is_empty() || key == "pending" || jpeg.is_empty() {
            return None;
        }
        if let Some(url) = self.cached(key) {
            return Some(url);
        }
        if let Some(at) = self.retry_after.get(key) {
            if Instant::now() < *at {
                return None;
            }
        }
        let Some(prepared) = discord_jpeg(jpeg) else {
            self.retry_after.insert(key.to_string(), Instant::now() + Duration::from_secs(120));
            return None;
        };
        match upload_cover(&self.agent, &prepared) {
            Some(url) => {
                self.retry_after.remove(key);
                self.urls.insert(key.to_string(), url.clone());
                Some(url)
            }
            None => {
                self.retry_after.insert(key.to_string(), Instant::now() + Duration::from_secs(45));
                None
            }
        }
    }
}

/// Discord's asset proxy wants a square image. The library thumbnail is at most 256px,
/// so this crops to a square and scales it to 512 before upload.
fn discord_jpeg(src: &[u8]) -> Option<Vec<u8>> {
    let image = image::load_from_memory(src).ok()?;
    let side = image.width().min(image.height());
    if side == 0 {
        return None;
    }
    let x = (image.width() - side) / 2;
    let y = (image.height() - side) / 2;
    let cropped = image.crop_imm(x, y, side, side);
    let sized = if side == 512 {
        cropped
    } else {
        cropped.resize_exact(512, 512, image::imageops::FilterType::Triangle)
    };
    let rgb = sized.to_rgb8();
    let mut out = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 80);
    encoder.encode(rgb.as_raw(), 512, 512, image::ExtendedColorType::Rgb8).ok()?;
    Some(out)
}

fn upload_cover(agent: &ureq::Agent, jpeg: &[u8]) -> Option<String> {
    // Discord's media proxy fetches the activity image. envs.sh answers HEAD with
    // the real size and an image content type. Catbox answers HEAD with
    // Content-Length: 0, so the proxy stores an empty asset and the client draws
    // a question mark even though GET would have returned the JPEG.
    if let Some(url) = post_jpeg(agent, "https://envs.sh", &[], jpeg, "file") {
        if image_head_ok(agent, &url) {
            return Some(url);
        }
    }
    let url = post_jpeg(
        agent,
        "https://catbox.moe/user/api.php",
        &[("reqtype", "fileupload")],
        jpeg,
        "fileToUpload",
    )?;
    if image_get_ok(agent, &url) {
        Some(url)
    } else {
        None
    }
}

fn image_head_ok(agent: &ureq::Agent, url: &str) -> bool {
    let response = agent.request("HEAD", url).call().ok();
    let Some(response) = response else {
        return false;
    };
    response.status() == 200
        && image_headers_ok(response.header("content-type"), response.header("content-length"))
}

fn image_get_ok(agent: &ureq::Agent, url: &str) -> bool {
    let response = agent.get(url).call().ok();
    let Some(response) = response else {
        return false;
    };
    if response.status() != 200 || !is_image_type(response.header("content-type")) {
        return false;
    }
    // A JPEG is not UTF-8. Read one byte instead of decoding the body as text.
    let mut byte = [0u8; 1];
    response.into_reader().read(&mut byte).ok() == Some(1)
}

fn is_image_type(content_type: Option<&str>) -> bool {
    content_type.unwrap_or("").starts_with("image/")
}

fn image_headers_ok(content_type: Option<&str>, content_length: Option<&str>) -> bool {
    let length = content_length.and_then(|value| value.parse::<u64>().ok()).unwrap_or(0);
    is_image_type(content_type) && length > 0
}

fn reply_is_error(body: &str) -> bool {
    body.contains("\"evt\":\"ERROR\"") || body.contains("\"evt\": \"ERROR\"")
}

fn post_jpeg(
    agent: &ureq::Agent,
    endpoint: &str,
    fields: &[(&str, &str)],
    jpeg: &[u8],
    file_field: &str,
) -> Option<String> {
    let boundary = multipart_boundary(jpeg);
    let mut body = Vec::with_capacity(jpeg.len() + 512);
    for (name, value) in fields {
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n")
                .as_bytes(),
        );
    }
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        format!(
            "Content-Disposition: form-data; name=\"{file_field}\"; filename=\"cover.jpg\"\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(b"Content-Type: image/jpeg\r\n\r\n");
    body.extend_from_slice(jpeg);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let response = agent
        .post(endpoint)
        .set("Content-Type", &format!("multipart/form-data; boundary={boundary}"))
        .set("User-Agent", "KaltVox")
        .send_bytes(&body)
        .ok()?;
    let text = response.into_string().ok()?;
    hosted_url(&text)
}

fn hosted_url(text: &str) -> Option<String> {
    let url = text.trim();
    if url.starts_with("https://") && !url.contains(char::is_whitespace) && url.len() <= 256 {
        Some(url.to_string())
    } else {
        None
    }
}

fn multipart_boundary(jpeg: &[u8]) -> String {
    let mut n = 0u32;
    loop {
        let boundary = format!("----KaltVoxCover{n:08x}");
        if !jpeg.windows(boundary.len()).any(|window| window == boundary.as_bytes()) {
            return boundary;
        }
        n = n.wrapping_add(1);
    }
}

fn encode_frame(op: u32, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(&op.to_le_bytes());
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(body);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageEncoder;

    #[test]
    fn frame_header_is_little_endian_opcode_and_length() {
        let frame = encode_frame(1, br#"{"a":1}"#);
        assert_eq!(&frame[..4], &1u32.to_le_bytes());
        assert_eq!(&frame[4..8], &7u32.to_le_bytes());
        assert_eq!(&frame[8..], br#"{"a":1}"#);
    }

    fn sample_update() -> Update {
        Update {
            show: true,
            paused: true,
            title: "Night Bus".into(),
            state: "Ada — Line".into(),
            cover_text: "Line".into(),
            start_ms: Some(1),
            cover_key: String::new(),
            cover_jpeg: None,
        }
    }

    #[test]
    fn paused_activity_has_no_elapsed_clock() {
        let json = activity_json(&sample_update(), true, None);
        assert_eq!(json["type"], 2);
        assert_eq!(json["details"], "Night Bus");
        assert_eq!(json["state"], "Ada — Line");
        assert!(json.get("timestamps").is_none());
        assert!(json.get("assets").is_none());
    }

    #[test]
    fn activity_uses_the_track_cover_url_instead_of_the_app_icon() {
        let json = activity_json(&sample_update(), true, Some("https://files.example/cover.jpg"));
        assert_eq!(json["assets"]["large_image"], "https://files.example/cover.jpg");
        assert_eq!(json["assets"]["large_text"], "Line");
        let bare = activity_json(&sample_update(), true, Some("not-a-url"));
        assert!(bare.get("assets").is_none());
    }

    #[test]
    fn discord_jpeg_is_a_512_square() {
        let mut raw = Vec::new();
        let pixels: Vec<u8> = (0..8 * 4 * 3).map(|i| (i * 13) as u8).collect();
        image::codecs::png::PngEncoder::new(&mut raw)
            .write_image(&pixels, 8, 4, image::ExtendedColorType::Rgb8)
            .unwrap();
        let jpeg = discord_jpeg(&raw).unwrap();
        let decoded = image::load_from_memory(&jpeg).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (512, 512));
    }

    #[test]
    fn hosted_url_accepts_one_https_line_and_rejects_a_page() {
        assert_eq!(
            hosted_url("https://envs.sh/hmQTBrro.jpg\n"),
            Some("https://envs.sh/hmQTBrro.jpg".to_string())
        );
        assert!(hosted_url("<html>no</html>").is_none());
        assert!(hosted_url(&format!("https://example.com/{}", "a".repeat(300))).is_none());
    }

    #[test]
    fn image_headers_require_a_real_length() {
        assert!(image_headers_ok(Some("image/jpeg"), Some("4725")));
        assert!(!image_headers_ok(Some("image/jpeg"), Some("0")));
        assert!(!image_headers_ok(Some("text/html"), Some("4725")));
    }

    #[test]
    fn error_reply_is_the_event_not_a_title() {
        assert!(reply_is_error(r#"{"evt":"ERROR","data":{"message":"no"}}"#));
        assert!(!reply_is_error(r#"{"evt":null,"data":{"details":"Invalid Love"}}"#));
    }

    #[test]
    fn ipc_candidates_include_the_runtime_socket() {
        let paths = ipc_paths();
        assert!(
            paths
                .iter()
                .any(|path| { path.file_name().and_then(|n| n.to_str()) == Some("discord-ipc-0") })
        );
    }
}
