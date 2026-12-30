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
//! The application id is public: Discord shows it to every client on this machine.
//! Create one at <https://discord.com/developers/applications>. An unknown id is rejected
//! with "Invalid Client ID" and no status is published.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;
const OP_CLOSE: u32 = 2;
const OP_PING: u32 = 3;
const OP_PONG: u32 = 4;

/// What the player is doing, from the actor thread's point of view.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub enabled: bool,
    pub client_id: String,
    pub active: bool,
    pub paused: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub position_secs: f64,
}

#[derive(Clone, Debug, PartialEq)]
struct Update {
    client_id: String,
    show: bool,
    paused: bool,
    title: String,
    state: String,
    start_ms: Option<u64>,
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
        let client_id = normalize_client_id(&view.client_id);
        let show = view.enabled && !client_id.is_empty() && view.active && !view.title.is_empty();
        let state = presence_state(&view.artist, &view.album);
        let identity =
            format!("{client_id}|{}|{show}|{}|{}|{state}", view.enabled, view.paused, view.title);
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
            client_id,
            show,
            paused: view.paused,
            title: view.title,
            state,
            start_ms: self.start_ms,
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

fn normalize_client_id(raw: &str) -> String {
    let digits: String = raw.chars().filter(|ch| ch.is_ascii_digit()).collect();
    if (17..=20).contains(&digits.len()) {
        digits
    } else {
        String::new()
    }
}

fn unix_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn worker(rx: Receiver<Cmd>) {
    let mut session: Option<Session> = None;
    let mut current: Option<Update> = None;
    loop {
        let cmd = match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(cmd) => cmd,
            Err(RecvTimeoutError::Timeout) => {
                if let Some(update) = current.clone() {
                    session = apply(session, &update);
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
                    session = apply(session, &update);
                }
            }
        }
    }
}

fn apply(session: Option<Session>, update: &Update) -> Option<Session> {
    if !update.show {
        if let Some(mut session) = session {
            session.clear();
        }
        return None;
    }
    let mut session = match session {
        Some(session) if session.client_id == update.client_id => session,
        Some(mut previous) => {
            previous.clear();
            Session::connect(&update.client_id)?
        }
        None => Session::connect(&update.client_id)?,
    };
    if session.set_activity(update).is_err() {
        return None;
    }
    Some(session)
}

struct Session {
    client_id: String,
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
    fn connect(client_id: &str) -> Option<Self> {
        let stream = connect_any()?;
        let mut session = Self {
            client_id: client_id.to_string(),
            stream,
            nonce: 1,
            listening_ok: true,
        };
        let hello = serde_json::json!({ "v": 1, "client_id": client_id });
        session.write_op(OP_HANDSHAKE, &hello.to_string()).ok()?;
        let reply = session.read_frame().ok()?;
        if reply.0 == OP_CLOSE {
            return None;
        }
        Some(session)
    }

    fn set_activity(&mut self, update: &Update) -> Result<(), ()> {
        let activity = activity_json(update, self.listening_ok);
        let nonce = self.nonce.to_string();
        self.nonce = self.nonce.wrapping_add(1);
        let frame = serde_json::json!({
            "cmd": "SET_ACTIVITY",
            "args": { "pid": std::process::id(), "activity": activity },
            "nonce": nonce,
        });
        self.write_op(OP_FRAME, &frame.to_string())?;
        if let Ok((op, body)) = self.read_frame() {
            if op == OP_CLOSE {
                return Err(());
            }
            if op == OP_PING {
                let _ = self.write_op(OP_PONG, &body);
            } else if self.listening_ok && body.contains("Invalid") && update.show {
                self.listening_ok = false;
                return self.set_activity(update);
            }
        }
        Ok(())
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
            let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
            let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));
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

fn activity_json(update: &Update, listening: bool) -> serde_json::Value {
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
    activity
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

    #[test]
    fn frame_header_is_little_endian_opcode_and_length() {
        let frame = encode_frame(1, br#"{"a":1}"#);
        assert_eq!(&frame[..4], &1u32.to_le_bytes());
        assert_eq!(&frame[4..8], &7u32.to_le_bytes());
        assert_eq!(&frame[8..], br#"{"a":1}"#);
    }

    #[test]
    fn client_id_keeps_a_discord_snowflake() {
        assert_eq!(normalize_client_id(" 123456789012345678 "), "123456789012345678");
        assert!(normalize_client_id("nope").is_empty());
        assert!(normalize_client_id("123").is_empty());
    }

    #[test]
    fn paused_activity_has_no_elapsed_clock() {
        let update = Update {
            client_id: "123456789012345678".into(),
            show: true,
            paused: true,
            title: "Night Bus".into(),
            state: "Ada — Line".into(),
            start_ms: Some(1),
        };
        let json = activity_json(&update, true);
        assert_eq!(json["type"], 2);
        assert_eq!(json["details"], "Night Bus");
        assert_eq!(json["state"], "Ada — Line");
        assert!(json.get("timestamps").is_none());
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
