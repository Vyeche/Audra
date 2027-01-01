//! A local control socket, for automation and testing (`--control`): a
//! program on this computer, run by the same user, can press Audra's keys,
//! read its state and take a picture of its window, one JSON line per
//! request and one per reply. The owner, 2026-11-07: "You can create a mcp
//! layer and hook into any control", so a Claude session can test Audra on
//! the unit without anyone at the mouse (COSMIC's screenshot portal wants a
//! person's click, and Wayland has no synthetic clicks without root).
//! `tools/mcp/audra_mcp.py` puts these commands up as MCP tools.
//!
//! Off unless Audra was started with `--control`. The socket lives in the
//! user's runtime folder (`$XDG_RUNTIME_DIR/audra-control.sock`, the
//! simulation's `audra-mock-control.sock`), readable
//! and writable by the user alone.
//!
//! Requests (`{"cmd": ...}`):
//! - `keys`: the Control Room keys, with whether each is lit and can be
//!   pressed.
//! - `press` `{"key": "MONO"}`: presses one, as a click would.
//! - `view` `{"to": "mixer" | "matrix" | "quick"}`: switches the view.
//! - `fold` `{"strip": 0}`: folds or unfolds input strip N, as its switch
//!   does (filming the fold's motion, 2026-11-15).
//! - `state`: the view, the mix being edited, the Control Room's switches,
//!   what the device says about Mono, the notice showing.
//! - `screenshot` `{"path": "/abs/file.png"}`: saves the window as it is.
//! - `clap`: one clap through Reverb and Echo (the page's "Hear a clap"),
//!   for checking the FX path; refused while both are off.
//! - `snapshot` `{"n": 1..8}`: recalls a stored snapshot, as a click on
//!   its key would.
//! - `fx` `{"unit": "reverb" | "echo", "on": true | false}`: switches an
//!   effect, as its key on the Reverb & Echo page would.
//! - `strip` `{"strip": "PB1" | "IN3", "action": ...}`: one channel's
//!   split, fader and pan, as its controls would, into output pair `out`
//!   (0, Main 1/2, unless given): `split` / `join` its pair, `fader`
//!   `{"db": -20}` (never above 0 dB from here), `pan` `{"pan": -100..100}`,
//!   `pan_reset` (a double-click on the knob). `join` on AN1/2 is refused
//!   when it would change AN2 (48V on, PAD off, unmuted), or while a 48V
//!   press waits for its second: a person does that in the window. A
//!   `snapshot` is refused when it would link AN1/2 with 48V on AN1 only,
//!   or PAD or mute on AN2 only. For checks at the unit
//!   (#59: the owner, 2026-12-10, "drive the whole thing").
//! - `input` `{"strip": "IN1", "action": ...}`: a mic or instrument input's
//!   EQ and AutoSet, as their controls would: `read` (gain, EQ, AutoSet,
//!   Record with EQ), `eq` `{"on": bool}`, `band` `{"band": 1..3, "db":
//!   -20..0, "hz": 20..20000}` (cuts only from here: a boost could be loud
//!   in the speakers), `low_cut` `{"hz": 0 | 20..500}` (0 switches it off),
//!   `autoset` `{"on": bool}` (it only ever turns gain down). Switching
//!   the EQ on, or moving a band, is refused while that input or its pair
//!   holds a boost, unless `"allow_boost": true` (both reviewers: the
//!   owner's own presets hold boosts). `ok` is read back from the unit.
//! - `record_eq` `{"on": bool}`: the Babyface's "Record with EQ" (what the
//!   computer records and streams); on is refused the same way.
//! - `rec` `{"action": "start" | "stop" | "read"}`: Rec in the top bar;
//!   the reply gives the take's state (starting, recording, saved with its
//!   file and length, or failed and why). No start while locked. For the driver checks at the unit
//!   (#68, #77: the owner, 2026-12-20, "add a mcp layer so you can test
//!   it out").

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use iced::futures::{SinkExt, Stream};
use iced::Task;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::sync::oneshot;
use tuxmix_core::RmeDevice;

use crate::app::{Message, TuxMix};

/// Where a request's answer goes: the connection that sent it waits on it.
#[derive(Clone)]
pub struct Reply(Arc<Mutex<Option<oneshot::Sender<String>>>>);

impl std::fmt::Debug for Reply {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Reply")
    }
}

impl Reply {
    /// Answers the request (once; later answers are dropped).
    pub fn send(&self, value: Value) {
        if let Some(tx) = self.0.lock().ok().and_then(|mut slot| slot.take()) {
            let _ = tx.send(value.to_string());
        }
    }
}

/// One request from the socket.
#[derive(Debug, Clone)]
pub struct Request {
    pub cmd: Value,
    pub reply: Reply,
}

/// The longest request line the socket takes; a longer one is refused and
/// its connection closed (issue #22: there was no limit).
const MAX_LINE: usize = 64 * 1024;
/// A connection that sends nothing for this long is closed.
const IDLE_FOR: Duration = Duration::from_secs(60);
/// How long a request waits for the app's answer.
const ANSWER_IN: Duration = Duration::from_secs(10);

/// The socket's path: the user's runtime folder, else a folder of the
/// user's own in the temp folder (`private_dir`). The simulation has its
/// own, so a `--mock --control` run never takes the real instance's socket
/// over (the harden review).
pub fn socket_path(mock: bool) -> PathBuf {
    runtime_dir().join(if mock { "audra-mock-control.sock" } else { "audra-control.sock" })
}

/// Where this user's sockets go: the runtime folder, or the user's own
/// folder in the temp folder (made private by `private_dir` before use).
pub(crate) fn runtime_dir() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join(format!("audra-{}", own_uid().unwrap_or(0))))
}

/// This process's user id, read from `/proc/self` (no `unsafe`).
pub(crate) fn own_uid() -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/proc/self").ok().map(|m| m.uid())
}

/// The socket's folder, made private before the socket is: the runtime
/// folder already is (0700, the user's); the temp folder's fallback is
/// created 0700, and one that exists must be the user's and closed to
/// others. In the shared temp folder the socket used to be bound first and
/// closed after, open to others between (issue #22).
pub(crate) fn private_dir(dir: &Path) -> Result<(), String> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    if std::env::var_os("XDG_RUNTIME_DIR").is_some_and(|v| Path::new(&v) == dir) {
        return Ok(());
    }
    match std::fs::DirBuilder::new().mode(0o700).create(dir) {
        Ok(()) => return Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e.to_string()),
    }
    let meta = std::fs::symlink_metadata(dir).map_err(|e| e.to_string())?;
    if !meta.is_dir() || Some(meta.uid()) != own_uid() || meta.permissions().mode() & 0o077 != 0 {
        return Err(format!("{} is not a private folder of this user's", dir.display()));
    }
    Ok(())
}

/// The listener: each line on a connection becomes a `Message::Control`,
/// and its reply goes back on the same connection.
pub fn worker(mock: &bool) -> impl Stream<Item = Message> {
    let path = socket_path(*mock);
    iced::stream::channel(16, move |out: iced::futures::channel::mpsc::Sender<Message>| async move {
        // Another Audra already answers there: leave it be.
        if std::os::unix::net::UnixStream::connect(&path).is_ok() {
            log::warn!("control socket {} is in use by another Audra", path.display());
            return;
        }
        if let Some(dir) = path.parent() {
            if let Err(e) = private_dir(dir) {
                log::warn!("control socket not started: {e}");
                return;
            }
        }
        let _ = std::fs::remove_file(&path);
        let listener = match tokio::net::UnixListener::bind(&path) {
            Ok(l) => l,
            Err(e) => {
                log::warn!("control socket {}: {e}", path.display());
                return;
            }
        };
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
        log::info!("control socket listening on {}", path.display());
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                continue;
            };
            let mut out = out.clone();
            tokio::spawn(async move {
                let (read, mut write) = stream.into_split();
                let mut reader = BufReader::new(read);
                loop {
                    // One line, at most `MAX_LINE`, within `IDLE_FOR`.
                    let mut buf = Vec::new();
                    let got = tokio::time::timeout(IDLE_FOR, (&mut reader).take(MAX_LINE as u64 + 1).read_until(b'\n', &mut buf)).await;
                    match got {
                        Ok(Ok(n)) if n > 0 => {}
                        _ => break,
                    }
                    if buf.len() > MAX_LINE && buf.last() != Some(&b'\n') {
                        let refused = json!({"ok": false, "error": format!("request longer than {MAX_LINE} bytes")});
                        let _ = write.write_all(format!("{refused}\n").as_bytes()).await;
                        break;
                    }
                    let line = String::from_utf8_lossy(&buf);
                    let line = line.trim();
                    if line.is_empty() {
                        continue;
                    }
                    let answer = match serde_json::from_str::<Value>(line) {
                        Ok(cmd) => {
                            let (tx, rx) = oneshot::channel();
                            let reply = Reply(Arc::new(Mutex::new(Some(tx))));
                            if out.send(Message::Control(Request { cmd, reply })).await.is_err() {
                                break;
                            }
                            match tokio::time::timeout(ANSWER_IN, rx).await {
                                Ok(Ok(answer)) => answer,
                                Ok(Err(_)) => json!({"ok": false, "error": "no answer"}).to_string(),
                                Err(_) => json!({"ok": false, "error": "no answer in time"}).to_string(),
                            }
                        }
                        Err(e) => json!({"ok": false, "error": format!("not JSON: {e}")}).to_string(),
                    };
                    if write.write_all(format!("{answer}\n").as_bytes()).await.is_err() {
                        break;
                    }
                }
            });
        }
    })
}

/// The Control Room keys as JSON.
fn keys(state: &TuxMix) -> Value {
    let keys: Vec<Value> = crate::control_room::key_specs(state)
        .into_iter()
        .map(|k| json!({"key": k.label, "lit": k.active, "enabled": k.on_press.is_some(), "tip": k.tip}))
        .collect();
    json!(keys)
}

/// What a test needs to read back.
fn snapshot(state: &TuxMix) -> Value {
    let cr = &state.control_room;
    json!({
        "view": format!("{:?}", state.view),
        // The theme shown, and the desktop's light or dark while followed
        // (issue #21), for a test to read back.
        "theme": {
            "shown": crate::theme::themes()[state.theme_shown.min(crate::theme::themes().len() - 1)].name,
            "follow_desktop": state.theme_desktop,
            "desktop_dark": state.desktop_dark,
        },
        "editing_mix": crate::sidebar::mix_name(state, state.sel_out),
        "control_room": {
            "mono": cr.mono,
            "speaker_b": cr.speaker_b,
            "talkback": cr.talkback,
            "ext_in": cr.ext_in,
            "dimmed": cr.is_dimmed(),
            "main": crate::sidebar::mix_name(state, cr.assign.main),
        },
        "device": {
            "can_mono": state.device.can_mono(),
            "mono_out": state.device.mono_out(),
        },
        "notice": state.notice.as_ref().map(|(n, _)| n.clone()),
    })
}

/// Handles one request. A press or a view change goes through `update`,
/// as a click would; a screenshot waits for the window's next frame.
pub fn handle(state: &mut TuxMix, req: Request) -> Task<Message> {
    let cmd = req.cmd.get("cmd").and_then(Value::as_str).unwrap_or("");
    match cmd {
        "keys" => {
            req.reply.send(json!({"ok": true, "keys": keys(state)}));
            Task::none()
        }
        "state" => {
            req.reply.send(json!({"ok": true, "state": snapshot(state)}));
            Task::none()
        }
        "press" => {
            let want = req.cmd.get("key").and_then(Value::as_str).unwrap_or("").to_uppercase();
            let spec = crate::control_room::key_specs(state).into_iter().find(|k| k.label.eq_ignore_ascii_case(&want));
            match spec.map(|k| (k.label, k.on_press)) {
                Some((label, Some(message))) => {
                    let task = crate::app::update(state, message);
                    let lit = crate::control_room::key_specs(state).into_iter().find(|k| k.label == label).map(|k| k.active);
                    req.reply.send(json!({"ok": true, "key": label, "lit": lit, "state": snapshot(state)}));
                    task
                }
                Some((label, None)) => {
                    req.reply.send(json!({"ok": false, "error": format!("{label} can't be pressed now")}));
                    Task::none()
                }
                None => {
                    req.reply.send(json!({"ok": false, "error": format!("no key {want}"), "keys": keys(state)}));
                    Task::none()
                }
            }
        }
        "input" => {
            let (task, reply) = input(state, &req.cmd);
            req.reply.send(reply);
            task
        }
        "record_eq" => {
            let Some(on) = req.cmd.get("on").and_then(Value::as_bool) else {
                req.reply.send(json!({"ok": false, "error": "on: true or false"}));
                return Task::none();
            };
            if state.ui_locked {
                req.reply.send(json!({"ok": false, "error": "Audra is locked: unlock it first"}));
                return Task::none();
            }
            let allow = req.cmd.get("allow_boost").and_then(Value::as_bool) == Some(true);
            if on && !allow {
                if let Some(b) = (0..state.device.inputs().len()).find_map(|i| boost_on(state, i)) {
                    req.reply.send(json!({"ok": false, "error": format!("{b}: Record with EQ would put it in what the computer records; pass allow_boost")}));
                    return Task::none();
                }
            }
            let task = crate::app::update(state, Message::EqForRecordChanged(on));
            let now = state.device.settings().eq_for_record;
            req.reply.send(json!({"ok": now == on, "record_eq": now, "notice": notice(state)}));
            task
        }
        "rec" => {
            let action = req.cmd.get("action").and_then(Value::as_str).unwrap_or("");
            let reply = match action {
                "read" => take_report(state),
                // Never a take begun from a script while on air.
                "start" if state.ui_locked => json!({"ok": false, "error": "Audra is locked: unlock it first"}),
                "start" if state.recorder.is_some() => json!({"ok": false, "error": "already recording", "take": take_report(state)}),
                "start" => {
                    let task = crate::app::update(state, Message::RecordToggle);
                    let r = take_report(state);
                    let ok = state.recorder.is_some();
                    req.reply.send(json!({"ok": ok, "take": r, "notice": notice(state)}));
                    return task;
                }
                "stop" => match state.recorder.take() {
                    None => json!({"ok": false, "error": "not recording"}),
                    // Stopped here, so the reply names this take, not the
                    // newest file (both reviewers).
                    Some(mut rec) => {
                        rec.stop();
                        let done = rec.state();
                        crate::app::say_take(state, done.clone());
                        let (ok, take) = match done {
                            crate::recorder::RecState::Saved { path, seconds, why, .. } => (true, json!({"state": "saved", "path": path, "seconds": seconds, "why": why})),
                            crate::recorder::RecState::Failed(e) => (false, json!({"state": "failed", "why": e})),
                            other => (false, json!({"state": format!("{other:?}")})),
                        };
                        json!({"ok": ok, "take": take, "notice": notice(state)})
                    }
                },
                _ => json!({"ok": false, "error": "action: start, stop or read"}),
            };
            req.reply.send(reply);
            Task::none()
        }
        "strip" => {
            let (task, reply) = strip(state, &req.cmd);
            req.reply.send(reply);
            task
        }
        // "Hear a clap" (the Reverb & Echo page's key): one clap through
        // the effects, for checking the FX path end to end.
        "clap" => {
            let running = state.fx_loop.is_some();
            let task = crate::app::update(state, Message::FxAudition);
            req.reply.send(json!({"ok": running, "error": (!running).then_some("Reverb and Echo are off")}));
            task
        }
        "snapshot" => {
            let n = req.cmd.get("n").and_then(Value::as_u64).filter(|n| (1..=8).contains(n));
            match n {
                // Locked, a snapshot isn't loaded: said, where it answered
                // "ok" with the snapshot's name (Opus's review, 2027-01-01).
                Some(_) if state.ui_locked => {
                    req.reply.send(json!({"ok": false, "error": "Audra is locked: unlock it first"}));
                    Task::none()
                }
                Some(n) if state.stored_snapshots[n as usize - 1] => {
                    if let Some(why) = snapshot_refused(state, n as usize) {
                        req.reply.send(json!({"ok": false, "error": why}));
                        return Task::none();
                    }
                    if crate::app::slot_scene(state, n as usize).is_none() {
                        // The window says so too; here it answered "ok".
                        req.reply.send(json!({"ok": false, "error": format!("snapshot {n} couldn't be read")}));
                        return crate::app::update(state, Message::SnapshotClicked(n as u8));
                    }
                    // A person's first press on the link named what it would
                    // change then, not what this snapshot brings (Opus).
                    state.link_armed = None;
                    let task = crate::app::update(state, Message::SnapshotClicked(n as u8));
                    let name = crate::app::snapshot_title(state, Some(n as usize));
                    req.reply.send(json!({"ok": true, "snapshot": name, "reverb": state.fx.reverb_on, "echo": state.fx.echo_on, "state": snapshot(state)}));
                    task
                }
                Some(n) => {
                    req.reply.send(json!({"ok": false, "error": format!("snapshot {n} is empty")}));
                    Task::none()
                }
                None => {
                    req.reply.send(json!({"ok": false, "error": "n: 1 to 8"}));
                    Task::none()
                }
            }
        }
        "fx" => {
            let unit = match req.cmd.get("unit").and_then(Value::as_str).unwrap_or("") {
                "reverb" => Some(crate::fx::Unit::Reverb),
                "echo" => Some(crate::fx::Unit::Echo),
                _ => None,
            };
            match (unit, req.cmd.get("on").and_then(Value::as_bool)) {
                (Some(unit), Some(on)) => {
                    let task = crate::app::update(state, Message::FxOn(unit, on));
                    req.reply.send(json!({"ok": true, "reverb": state.fx.reverb_on, "echo": state.fx.echo_on}));
                    task
                }
                _ => {
                    req.reply.send(json!({"ok": false, "error": "unit: reverb or echo; on: true or false"}));
                    Task::none()
                }
            }
        }
        "view" => {
            let view = match req.cmd.get("to").and_then(Value::as_str).unwrap_or("") {
                "mixer" => Some(crate::app::View::Mixer),
                "matrix" => Some(crate::app::View::Matrix),
                "quick" => Some(crate::app::View::Quick),
                _ => None,
            };
            match view {
                Some(v) => {
                    let task = crate::app::update(state, Message::SetView(v));
                    req.reply.send(json!({"ok": true, "state": snapshot(state)}));
                    task
                }
                None => {
                    req.reply.send(json!({"ok": false, "error": "to: mixer, matrix or quick"}));
                    Task::none()
                }
            }
        }
        // The helper cat: its state, and its interactions by name (pet, its
        // menu and picks, a jump), for testing it (`tools/mcp`).
        "cat_state" => {
            req.reply.send(json!({"ok": true, "cat": crate::helper::report(state)}));
            Task::none()
        }
        "cat" => {
            let name = req.cmd.get("action").and_then(Value::as_str).unwrap_or("");
            if name == "jump" {
                let r = crate::helper::jump_now(state);
                req.reply.send(json!({"ok": r.is_ok(), "error": r.err(), "cat": crate::helper::report(state)}));
                return Task::none();
            }
            match crate::helper::action(state, name) {
                Ok(message) => {
                    let task = crate::app::update(state, message);
                    req.reply.send(json!({"ok": true, "cat": crate::helper::report(state)}));
                    task
                }
                Err(e) => {
                    req.reply.send(json!({"ok": false, "error": e}));
                    Task::none()
                }
            }
        }
        "fold" => {
            let i = req.cmd.get("strip").and_then(Value::as_u64).unwrap_or(0) as usize;
            let task = crate::app::update(state, Message::ToggleCollapse(tuxmix_core::ChannelId::Input(i)));
            req.reply.send(json!({"ok": true, "folded": state.collapsed.contains(&tuxmix_core::ChannelId::Input(i))}));
            task
        }
        "screenshot" => {
            let Some(path) = req.cmd.get("path").and_then(Value::as_str).map(PathBuf::from).filter(|p| p.is_absolute() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"))) else {
                req.reply.send(json!({"ok": false, "error": "path: an absolute .png path"}));
                return Task::none();
            };
            let Some(id) = state.window_id.filter(|_| !state.window_hidden) else {
                req.reply.send(json!({"ok": false, "error": "the window is hidden"}));
                return Task::none();
            };
            let reply = req.reply.clone();
            iced::window::screenshot(id).map(move |shot| {
                let size = shot.size;
                let result = crate::save_png(&path, &shot.rgba, size.width, size.height);
                match result {
                    Ok(()) => reply.send(json!({"ok": true, "path": path, "width": size.width, "height": size.height})),
                    Err(e) => reply.send(json!({"ok": false, "error": e.to_string()})),
                }
                Message::Tick
            })
        }
        _ => {
            req.reply.send(json!({"ok": false, "error": "cmd: keys, press, view, state, screenshot, strip, input, record_eq, rec, fx, clap, snapshot, fold, cat, cat_state"}));
            Task::none()
        }
    }
}

/// The notice showing, if any.
fn notice(state: &TuxMix) -> Option<String> {
    state.notice.as_ref().map(|(n, _)| n.clone())
}

/// The take Rec is on: starting, recording (with its file), or none.
fn take_report(state: &TuxMix) -> Value {
    match state.recorder.as_ref() {
        None => json!({"ok": true, "state": "idle"}),
        Some(r) => match r.state() {
            crate::recorder::RecState::Starting => json!({"ok": true, "state": "starting", "path": r.path}),
            crate::recorder::RecState::Recording => json!({"ok": true, "state": "recording", "path": r.path}),
            crate::recorder::RecState::Failed(e) => json!({"ok": false, "state": "failed", "why": e}),
            crate::recorder::RecState::Saved { path, seconds, why, .. } => json!({"ok": true, "state": "saved", "path": path, "seconds": seconds, "why": why}),
        },
    }
}

/// A band above 0 dB on input `i`, named ("AN1 band 2: +2.0 dB"), else
/// `None`.
fn boost_on(state: &TuxMix, i: usize) -> Option<String> {
    let eq = state.device.inputs().get(i)?.eq.as_ref()?;
    eq.bands.iter().enumerate().find(|(_, b)| b.gain_db > 0.0).map(|(n, b)| format!("{} band {}: {:+.1} dB", state.device.inputs()[i].name, n + 1, b.gain_db))
}

/// What `input` reads back about input `i`.
fn input_report(state: &TuxMix, i: usize) -> Value {
    let ch = state.device.inputs().get(i);
    let eq = ch.and_then(|c| c.eq.as_ref()).map(|eq| {
        json!({
            "on": eq.enabled,
            "bands": eq.bands.iter().map(|b| json!({"hz": b.freq_hz, "db": b.gain_db, "q": b.q, "type": format!("{:?}", b.band_type)})).collect::<Vec<_>>(),
            "low_cut_hz": eq.low_cut_freq_hz,
        })
    });
    json!({
        "gain": ch.and_then(|c| c.gain),
        "eq": eq,
        "autoset": state.autoset.contains(&i),
        "record_eq": state.device.settings().eq_for_record,
    })
}

/// `input`: a mic or instrument input's EQ and AutoSet ("IN1" is AN1).
fn input(state: &mut TuxMix, cmd: &Value) -> (Task<Message>, Value) {
    let name = cmd.get("strip").and_then(Value::as_str).unwrap_or("").trim().to_uppercase();
    let Some(i) = name.strip_prefix("IN").and_then(|n| n.parse::<usize>().ok()).filter(|n| *n >= 1).map(|n| n - 1) else {
        return (Task::none(), json!({"ok": false, "error": "strip: IN1, IN2 (1-based)"}));
    };
    let Some(ch) = state.device.inputs().get(i) else {
        return (Task::none(), json!({"ok": false, "error": format!("no strip {name} on this unit")}));
    };
    let has_eq = ch.eq.is_some();
    let has_gain = ch.gain.is_some();
    let action = cmd.get("action").and_then(Value::as_str).unwrap_or("");
    if action == "read" {
        return (Task::none(), json!({"ok": true, "strip": name, "input": input_report(state, i)}));
    }
    if state.ui_locked {
        return (Task::none(), json!({"ok": false, "error": "Audra is locked: unlock it first"}));
    }
    if !has_eq && matches!(action, "eq" | "band" | "low_cut") {
        return (Task::none(), json!({"ok": false, "error": format!("{name} has no EQ")}));
    }
    // A boost already in this input's bands, or its pair's (a linked pair
    // copies its EQ across), that a switch or a move would make heard.
    let allow = cmd.get("allow_boost").and_then(Value::as_bool) == Some(true);
    let boost = if allow { None } else { boost_on(state, i).or_else(|| boost_on(state, i ^ 1)) };
    let refuse = |why: String| (Task::none(), json!({"ok": false, "error": why}));
    let on = cmd.get("on").and_then(Value::as_bool);
    let hz = cmd.get("hz").and_then(Value::as_f64).filter(|h| h.is_finite() && *h >= 0.0).map(|h| h.round() as u64);
    // (the messages, and what the read-back must show for `ok`)
    let (messages, check): (Vec<Message>, Box<dyn Fn(&TuxMix) -> bool>) = match action {
        "eq" => match on {
            Some(true) if boost.is_some() => return refuse(format!("{}: switching the EQ on would make it heard; pass allow_boost", boost.unwrap_or_default())),
            Some(on) => (vec![Message::EqEnabled(i, on)], Box::new(move |s: &TuxMix| s.device.inputs()[i].eq.as_ref().is_some_and(|e| e.enabled == on))),
            None => return refuse("eq: on, true or false".into()),
        },
        "band" => {
            let Some(b) = cmd.get("band").and_then(Value::as_u64).filter(|b| (1..=3).contains(b)).map(|b| b as usize - 1) else {
                return refuse("band: 1 to 3".into());
            };
            let db = match cmd.get("db") {
                None => None,
                Some(v) => match v.as_f64().filter(|d| d.is_finite()) {
                    Some(d) if d > 0.0 => return refuse("db: cuts only from here (-20 to 0)".into()),
                    Some(d) => Some((d as f32).max(-20.0)),
                    None => return refuse("db: a number, -20 to 0".into()),
                },
            };
            if cmd.get("hz").is_some() && hz.is_none() {
                return refuse("hz: 20 to 20000".into());
            }
            let held = state.device.inputs()[i].eq.as_ref().map_or(0.0, |e| e.bands[b].gain_db);
            // Moving a band that boosts moves its boost: its gain goes
            // down first, and a move alone is refused (both reviewers).
            if hz.is_some() && db.is_none() && held > 0.0 && !allow {
                return refuse(format!("band {} boosts {held:+.1} dB: moving it would move the boost; give db too, or pass allow_boost", b + 1));
            }
            let mut m = Vec::new();
            if let Some(d) = db {
                m.push(Message::EqBandGain(i, b, d));
            }
            if let Some(h) = hz {
                m.push(Message::EqBandFreq(i, b, h.clamp(20, 20_000) as u16));
            }
            if m.is_empty() {
                return refuse("band: db and/or hz".into());
            }
            let want_hz = hz.map(|h| h.clamp(20, 20_000) as u16);
            (m, Box::new(move |s: &TuxMix| {
                s.device.inputs()[i].eq.as_ref().is_some_and(|e| db.is_none_or(|d| (e.bands[b].gain_db - d).abs() < 0.11) && want_hz.is_none_or(|h| e.bands[b].freq_hz == h))
            }))
        }
        "low_cut" => match hz {
            // A frequency switches it on (the driver's 0 is off).
            Some(0) => (vec![Message::EqLowCutEnabled(i, false)], Box::new(move |s: &TuxMix| s.device.inputs()[i].eq.as_ref().is_some_and(|e| e.low_cut_freq_hz == 0))),
            Some(h) => {
                let h = h.clamp(20, 500) as u16;
                (vec![Message::EqLowCutFreq(i, h)], Box::new(move |s: &TuxMix| s.device.inputs()[i].eq.as_ref().is_some_and(|e| e.low_cut_freq_hz == h)))
            }
            None => return refuse("low_cut: hz (0 is off)".into()),
        },
        "autoset" if !has_gain => return refuse(format!("{name} has no gain to set")),
        "autoset" => match on {
            Some(on) => (vec![Message::SetAutoSet(i, on)], Box::new(move |s: &TuxMix| s.autoset.contains(&i) == on)),
            None => return refuse("autoset: on, true or false".into()),
        },
        _ => return refuse("action: read, eq, band, low_cut, autoset".into()),
    };
    let before = notice(state);
    let tasks: Vec<Task<Message>> = messages.into_iter().map(|m| crate::app::update(state, m)).collect();
    // Read back: a connection without RME's protocol drops these quietly,
    // and a driver's refusal only shows as a notice (both reviewers).
    let ok = check(state);
    let said = notice(state).filter(|n| Some(n) != before.as_ref());
    (Task::batch(tasks), json!({"ok": ok, "strip": name, "action": action, "input": input_report(state, i), "notice": said}))
}

/// What a "join" of AN1/2 would switch on AN2. Asked whether or not the pair
/// is linked already: a snapshot can leave it linked with its sides apart,
/// and a join lines them up again (both reviewers, 2027-01-01). 48V counts
/// with the 48V confirm off too: that setting is for a person's own presses.
fn an2_changes(state: &TuxMix) -> Vec<&'static str> {
    let ins = state.device.inputs();
    let (Some(a), Some(b)) = (ins.first(), ins.get(1)) else {
        return Vec::new();
    };
    let mut changes = Vec::new();
    if a.phantom && !b.phantom {
        changes.push("48V on AN2");
    }
    if !a.pad && b.pad {
        changes.push("AN2's PAD off (+11 dB)");
    }
    if !a.mute && b.mute {
        changes.push("AN2 unmuted");
    }
    changes
}

/// Why AN1/2 can't be linked from here while a person's 48V press waits for
/// its second: that press would then power both mics (Fable, 2027-01-01).
fn waiting_48v(state: &TuxMix) -> Option<&'static str> {
    (0..2).any(|i| crate::app::phantom_armed(state, i)).then_some("a 48V press is waiting for its second in Audra: linking AN1/2 now would make it power both mics")
}

/// Why a script may not load this snapshot: it would leave AN1/2 linked with
/// 48V on AN1 alone, or the PAD or the mute on AN2 alone. A load never switches 48V on,
/// but the next start makes a linked pair's sides alike (`align_linked_pairs`).
fn snapshot_refused(state: &TuxMix, n: usize) -> Option<&'static str> {
    let scene = crate::app::slot_scene(state, n)?;
    let linked = scene.settings.input_pair_link.first().copied().unwrap_or_else(|| state.device.input_pair_linked_by_default(0));
    if !linked {
        return None;
    }
    let now = state.device.inputs();
    let (Some(a), Some(b), Some(na), Some(nb)) = (scene.inputs.first(), scene.inputs.get(1), now.first(), now.get(1)) else {
        return None;
    };
    // As the load lands them (`Scene::safe_preamps`).
    let phantom_apart = (a.phantom && na.phantom) && !(b.phantom && nb.phantom);
    let pad_apart = !(a.pad || na.pad) && (b.pad || nb.pad);
    let mute_apart = !a.mute && b.mute;
    if phantom_apart || pad_apart || mute_apart {
        return Some("this snapshot would link AN1/2 with 48V on AN1 only, or PAD or mute on AN2 only: a person has to load it in Audra");
    }
    if !state.device.input_pair_linked(0) {
        return waiting_48v(state);
    }
    None
}

/// `strip`: a channel by its name ("PB1", "IN3"; 1-based), and one of
/// split, join, fader, pan, pan_reset, as its controls would send it.
fn strip(state: &mut TuxMix, cmd: &Value) -> (Task<Message>, Value) {
    use tuxmix_core::ChannelId;
    let name = cmd.get("strip").and_then(Value::as_str).unwrap_or("").trim().to_uppercase();
    let (kind, n) = name.split_at(name.find(|c: char| c.is_ascii_digit()).unwrap_or(name.len()));
    let Some(n) = n.parse::<usize>().ok().filter(|n| *n >= 1) else {
        return (Task::none(), json!({"ok": false, "error": "strip: PB1, IN3 (1-based)"}));
    };
    let cid = match kind.trim() {
        "PB" => ChannelId::Playback(n - 1),
        "IN" => ChannelId::Input(n - 1),
        _ => return (Task::none(), json!({"ok": false, "error": "strip: PB or IN and a number"})),
    };
    // Only channels and output pairs the unit has (both reviewers: a huge
    // input number grew the saved link list until Audra ran out of memory).
    let d = &state.device;
    let sends = match cid {
        ChannelId::Playback(i) => d.playbacks().get(i).map(|c| c.volumes.len()),
        ChannelId::Input(i) => d.inputs().get(i).map(|c| c.volumes.len()),
        ChannelId::Output(_) => None,
    };
    let Some(sends) = sends else {
        return (Task::none(), json!({"ok": false, "error": format!("no strip {name} on this unit")}));
    };
    let out = match cmd.get("out") {
        None => 0,
        Some(v) => match v.as_u64().map(|o| o as usize).filter(|o| *o < sends) {
            Some(o) => o,
            None => return (Task::none(), json!({"ok": false, "error": format!("out: 0 to {}", sends.saturating_sub(1))})),
        },
    };
    if state.ui_locked {
        return (Task::none(), json!({"ok": false, "error": "Audra is locked: unlock it first"}));
    }
    let action = cmd.get("action").and_then(Value::as_str).unwrap_or("");
    // Linking AN1/2 copies AN1's 48V, PAD and mute onto AN2. On screen a
    // person confirms that with a second press; a script's second "join"
    // counted as one, and put 48V on AN2 with nobody there. So it's refused
    // here, and arms nothing: a person's first press isn't the script's to
    // finish, nor the script's the person's.
    if action == "join" && matches!(cid, ChannelId::Input(0 | 1)) {
        let changes = an2_changes(state);
        if !changes.is_empty() {
            let what = changes.join(" \u{b7} ");
            return (
                Task::none(),
                json!({"ok": false, "error": format!("linking AN1/2 would change AN2 ({what}): a person has to do it in Audra")}),
            );
        }
        if let Some(why) = waiting_48v(state) {
            return (Task::none(), json!({"ok": false, "error": why}));
        }
    }
    let message = match action {
        "split" => Message::StereoLinkChanged(cid, false),
        "join" => Message::StereoLinkChanged(cid, true),
        // Never louder than 0 dB from a script, and as a click on the
        // fader's lane: a rise of more than 6 dB glides, with its undo step
        // (both reviewers: a bare level change landed in one write).
        "fader" => match cmd.get("db").and_then(Value::as_f64) {
            Some(db) => {
                let v = 10f32.powf((db as f32).min(0.0) / 20.0);
                let pressed = crate::app::update(state, Message::FaderPressed(cid, out, v, None));
                let released = crate::app::update(state, Message::RangeCleared(cid));
                let said = state.notice.as_ref().map(|(n, _)| n.clone());
                return (Task::batch([pressed, released]), json!({"ok": true, "strip": name, "action": action, "out": out, "notice": said}));
            }
            None => return (Task::none(), json!({"ok": false, "error": "fader: db"})),
        },
        "pan" => match cmd.get("pan").and_then(Value::as_i64) {
            Some(p) => Message::PanChanged(cid, out, p.clamp(-100, 100) as i8),
            None => return (Task::none(), json!({"ok": false, "error": "pan: -100..100"})),
        },
        "pan_reset" => Message::PanReset(cid, out),
        _ => return (Task::none(), json!({"ok": false, "error": "action: split, join, fader, pan, pan_reset"})),
    };
    let task = crate::app::update(state, message);
    let said = state.notice.as_ref().map(|(n, _)| n.clone());
    (task, json!({"ok": true, "strip": name, "action": action, "out": out, "notice": said}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(state: &mut TuxMix, cmd: Value) -> Value {
        let (tx, mut rx) = oneshot::channel();
        let _ = handle(state, Request { cmd, reply: Reply(Arc::new(Mutex::new(Some(tx)))) });
        serde_json::from_str(&rx.try_recv().expect("an answer")).unwrap()
    }

    #[test]
    fn the_settings_switch_turns_the_link_on_and_keeps_it() {
        // The owner, 2026-12-10: a switch in the gear, no command line.
        let mut state = crate::app::new(true, None, None);
        assert!(!state.control_link);
        let _ = crate::app::update(&mut state, Message::SetControlLink(true));
        assert!(state.control_link && state.prefs_dirty);
        assert_eq!(crate::app::prefs_of(&state).control_link, Some(true));
        let _ = crate::app::update(&mut state, Message::SetControlLink(false));
        assert_eq!(crate::app::prefs_of(&state).control_link, None);
    }

    #[test]
    fn a_snapshot_asked_for_while_locked_is_refused_and_says_so() {
        let mut state = crate::app::new(true, None, None);
        state.stored_snapshots[0] = true;
        let _ = crate::app::update(&mut state, Message::SetUiLock(true));
        let r = ask(&mut state, json!({"cmd": "snapshot", "n": 1}));
        assert_eq!(r["ok"], false, "{r}");
        assert!(r["error"].as_str().is_some_and(|e| e.contains("locked")), "{r}");
    }

    #[test]
    fn the_socket_sets_an_inputs_eq_cuts_only_and_records() {
        let mut state = crate::app::new(true, None, None);
        let read = ask(&mut state, json!({"cmd": "input", "strip": "IN1", "action": "read"}));
        assert_eq!(read["ok"], true, "{read}");
        assert_eq!(ask(&mut state, json!({"cmd": "input", "strip": "IN1", "action": "eq", "on": true}))["input"]["eq"]["on"], true);
        // A boost is refused; a cut goes through, read back.
        assert_eq!(ask(&mut state, json!({"cmd": "input", "strip": "IN1", "action": "band", "band": 2, "db": 12.0}))["ok"], false);
        let r = ask(&mut state, json!({"cmd": "input", "strip": "IN1", "action": "band", "band": 2, "db": -18.0, "hz": 1000.0}));
        assert_eq!((r["ok"].clone(), r["input"]["eq"]["bands"][1]["db"].clone(), r["input"]["eq"]["bands"][1]["hz"].clone()), (json!(true), json!(-18.0), json!(1000)), "{r}");
        // With a boost in its bands (a preset's), switching the EQ on and
        // moving that band are refused unless allowed; so is Record with EQ.
        let _ = crate::app::update(&mut state, Message::EqBandGain(0, 2, 3.0));
        let _ = crate::app::update(&mut state, Message::EqEnabled(0, false));
        assert_eq!(ask(&mut state, json!({"cmd": "input", "strip": "IN1", "action": "eq", "on": true}))["ok"], false);
        assert_eq!(ask(&mut state, json!({"cmd": "input", "strip": "IN1", "action": "band", "band": 3, "hz": 4000}))["ok"], false);
        assert_eq!(ask(&mut state, json!({"cmd": "record_eq", "on": true}))["ok"], false);
        assert_eq!(ask(&mut state, json!({"cmd": "input", "strip": "IN1", "action": "eq", "on": true, "allow_boost": true}))["ok"], true);
        assert_eq!(ask(&mut state, json!({"cmd": "input", "strip": "IN1", "action": "band", "band": 3, "db": 0.0}))["ok"], true);
        assert_eq!(ask(&mut state, json!({"cmd": "input", "strip": "IN1", "action": "eq", "on": "yes"}))["ok"], false, "only true or false");
        assert_eq!(ask(&mut state, json!({"cmd": "input", "strip": "IN1", "action": "low_cut", "hz": 100}))["input"]["eq"]["low_cut_hz"], 100);
        assert_eq!(ask(&mut state, json!({"cmd": "input", "strip": "IN1", "action": "low_cut", "hz": 0}))["input"]["eq"]["low_cut_hz"], 0);
        assert_eq!(ask(&mut state, json!({"cmd": "input", "strip": "IN1", "action": "autoset", "on": true}))["input"]["autoset"], true);
        assert_eq!(ask(&mut state, json!({"cmd": "record_eq", "on": false}))["record_eq"], false);
        assert_eq!(ask(&mut state, json!({"cmd": "record_eq", "on": true}))["record_eq"], true);
        // Refused: no such input, a band out of range, and anything while
        // locked but a read.
        assert_eq!(ask(&mut state, json!({"cmd": "input", "strip": "IN99", "action": "read"}))["ok"], false);
        assert_eq!(ask(&mut state, json!({"cmd": "input", "strip": "IN1", "action": "band", "band": 4, "db": -3.0}))["ok"], false);
        assert_eq!(ask(&mut state, json!({"cmd": "rec", "action": "fly"}))["ok"], false);
        assert_eq!(ask(&mut state, json!({"cmd": "rec", "action": "read"}))["ok"], true);
        assert_eq!(ask(&mut state, json!({"cmd": "rec", "action": "stop"}))["ok"], false, "not recording");
        // A socket request is no undo step of its own.
        let (tx, _rx) = oneshot::channel();
        let req = Request { cmd: json!({"cmd": "rec", "action": "read"}), reply: Reply(Arc::new(Mutex::new(Some(tx)))) };
        assert!(!crate::app::is_undoable(&Message::Control(req)));
        state.ui_locked = true;
        assert_eq!(ask(&mut state, json!({"cmd": "input", "strip": "IN1", "action": "eq", "on": false}))["ok"], false);
        assert_eq!(ask(&mut state, json!({"cmd": "record_eq", "on": false}))["ok"], false);
        assert_eq!(ask(&mut state, json!({"cmd": "input", "strip": "IN1", "action": "read"}))["ok"], true);
    }

    #[test]
    fn the_socket_splits_pans_and_sets_a_strip_never_above_0_db() {
        let mut state = crate::app::new(true, None, None);
        assert_eq!(ask(&mut state, json!({"cmd": "strip", "strip": "PB1", "action": "split"}))["ok"], true);
        assert_eq!(ask(&mut state, json!({"cmd": "strip", "strip": "pb1", "action": "fader", "db": 6.0}))["ok"], true);
        let v = state.device.volume(tuxmix_core::ChannelId::Playback(0), 0).unwrap_or(9.0);
        assert!(v <= 1.0 + 1e-4, "capped at 0 dB: {v}");
        assert_eq!(ask(&mut state, json!({"cmd": "strip", "strip": "PB1", "action": "pan", "pan": 0}))["ok"], true);
        assert_eq!(ask(&mut state, json!({"cmd": "strip", "strip": "PB1", "action": "pan_reset"}))["ok"], true);
        assert_eq!(ask(&mut state, json!({"cmd": "strip", "strip": "PB1", "action": "join"}))["ok"], true);
        assert_eq!(ask(&mut state, json!({"cmd": "strip", "strip": "XY1", "action": "split"}))["ok"], false);
        assert_eq!(ask(&mut state, json!({"cmd": "strip", "strip": "PB0", "action": "split"}))["ok"], false);
        assert_eq!(ask(&mut state, json!({"cmd": "strip", "strip": "PB1", "action": "fly"}))["ok"], false);
        // Only what the unit has (both reviewers), and nothing while locked.
        assert_eq!(ask(&mut state, json!({"cmd": "strip", "strip": "IN100000000000", "action": "split"}))["ok"], false);
        assert_eq!(ask(&mut state, json!({"cmd": "strip", "strip": "PB1", "action": "pan", "pan": 0, "out": 99}))["ok"], false);
        assert_eq!(ask(&mut state, json!({"cmd": "strip", "strip": "PB1", "action": "pan", "pan": 0, "out": -1}))["ok"], false);
        state.ui_locked = true;
        assert_eq!(ask(&mut state, json!({"cmd": "strip", "strip": "PB1", "action": "fader", "db": -20.0}))["ok"], false);
    }

    /// The same "link AN1/2" sent twice was its own second press: it
    /// copied AN1's 48V onto AN2 with nobody at the unit (both reviewers,
    /// 2027-01-01).
    #[test]
    fn a_script_never_copies_48v_onto_an2_by_linking() {
        use tuxmix_core::ChannelId;
        // With the 48V confirm on, and with it off: a script isn't a person.
        for confirm in [true, false] {
            // Either strip's name links the pair.
            for strip in ["IN1", "IN2"] {
                let mut state = crate::app::new(true, None, None);
                state.confirm_48v = confirm;
                let _ = state.device.set_input_pair_linked(0, false);
                let _ = state.device.set_input_phantom(0, true);
                let _ = state.device.set_input_phantom(1, false);
                let on = |s: &TuxMix, i: usize| s.device.inputs()[i].phantom;
                assert!(on(&state, 0) && !on(&state, 1) && !state.device.input_pair_linked(0), "the test's own start");
                // All three sent first: what matters is where the 48V went.
                let said: Vec<_> = (0..3).map(|_| ask(&mut state, json!({"cmd": "strip", "strip": strip, "action": "join"}))).collect();
                assert!(!on(&state, 1), "48V reached AN2 (confirm {confirm}, {strip})");
                assert!(!state.device.input_pair_linked(0));
                assert!(said.iter().all(|r| r["ok"] == false), "refused, and said: {said:?}");
                // The script's asking is no first press for the person either.
                assert!(!crate::app::link_armed(&state));
                // Nor is the person's first press the script's to finish.
                if confirm {
                    let _ = crate::app::update(&mut state, Message::StereoLinkChanged(ChannelId::Input(0), true));
                    assert!(crate::app::link_armed(&state) && !on(&state, 1));
                    let _ = ask(&mut state, json!({"cmd": "strip", "strip": strip, "action": "join"}));
                    assert!(!on(&state, 1), "a script finished the person's first press ({strip})");
                    // The person's own second press still links.
                    let _ = crate::app::update(&mut state, Message::StereoLinkChanged(ChannelId::Input(0), true));
                    assert!(on(&state, 1) && state.device.input_pair_linked(0), "the person's second press");
                }
            }
        }
    }

    /// AN1 with 48V, AN2 without and the pair split, with a snapshot stored
    /// while it was linked in slot 1.
    fn split_with_a_linked_snapshot() -> TuxMix {
        let mut state = crate::app::new(true, None, None);
        let _ = state.device.set_input_pair_linked(0, true);
        let _ = state.device.set_input_phantom(0, true);
        state.mock_snapshots[0] = Some(state.device.capture_scene());
        state.stored_snapshots[0] = true;
        let _ = state.device.set_input_pair_linked(0, false);
        let _ = state.device.set_input_phantom(1, false);
        let ins = state.device.inputs();
        assert!(ins[0].phantom && !ins[1].phantom && !state.device.input_pair_linked(0), "the test's own start");
        state
    }

    /// A linked snapshot, then "join": the load left the pair linked with
    /// AN2's 48V off, and the join lined them up (both reviewers).
    #[test]
    fn a_script_never_puts_48v_on_an2_through_a_snapshot() {
        let mut state = split_with_a_linked_snapshot();
        let loaded = ask(&mut state, json!({"cmd": "snapshot", "n": 1}));
        let joined = ask(&mut state, json!({"cmd": "strip", "strip": "IN1", "action": "join"}));
        assert!(!state.device.inputs()[1].phantom, "48V reached AN2: {joined}");
        assert_eq!((loaded["ok"].clone(), joined["ok"].clone()), (json!(false), json!(false)), "{loaded} {joined}");
        // Loaded by the person, the pair is linked with its sides apart:
        // still not the script's to line up.
        let _ = crate::app::update(&mut state, Message::SnapshotClicked(1));
        assert!(state.device.input_pair_linked(0) && !state.device.inputs()[1].phantom, "the load itself");
        for strip in ["IN1", "IN2"] {
            let r = ask(&mut state, json!({"cmd": "strip", "strip": strip, "action": "join"}));
            assert!(!state.device.inputs()[1].phantom, "48V reached AN2 ({strip})");
            assert_eq!(r["ok"], false, "{r}");
        }
    }

    /// The snapshot alone, then a start: that makes linked mics alike.
    #[test]
    fn a_scripts_snapshot_leaves_no_48v_for_the_next_start() {
        let mut state = split_with_a_linked_snapshot();
        let _ = ask(&mut state, json!({"cmd": "snapshot", "n": 1}));
        crate::app::align_linked_pairs(&mut state);
        assert!(!state.device.inputs()[1].phantom, "48V reached AN2 at the next start");
        // With both sides alike, the same snapshot loads.
        let _ = state.device.set_input_phantom(0, false);
        let r = ask(&mut state, json!({"cmd": "snapshot", "n": 1}));
        assert_eq!(r["ok"], true, "{r}");
        assert!(state.device.input_pair_linked(0));
    }

    /// PAD or mute on AN2 alone, a 48V press waiting, a slot that can't be
    /// read: each refused, and nothing loaded.
    #[test]
    fn a_scripts_snapshot_is_refused_for_pad_mute_a_waiting_48v_and_a_bad_file() {
        for case in ["pad", "mute", "waiting", "unreadable"] {
            let mut state = crate::app::new(true, None, None);
            let _ = state.device.set_input_pair_linked(0, true);
            let _ = state.device.set_input_phantom(0, false);
            let _ = state.device.set_input_pad(0, false);
            let mut scene = state.device.capture_scene();
            for ch in &mut scene.inputs[..2] {
                ch.mute = false;
            }
            scene.inputs[1].mute = case == "mute";
            state.mock_snapshots[0] = (case != "unreadable").then_some(scene);
            state.stored_snapshots[0] = true;
            let _ = state.device.set_input_pair_linked(0, false);
            match case {
                "pad" => {
                    let _ = state.device.set_input_pad(1, true);
                }
                "waiting" => {
                    state.confirm_48v = true;
                    let _ = crate::app::update(&mut state, Message::PhantomPress(0));
                }
                _ => {}
            }
            let r = ask(&mut state, json!({"cmd": "snapshot", "n": 1}));
            assert_eq!(r["ok"], false, "{case}: {r}");
            assert!(!state.device.input_pair_linked(0), "{case}: loaded all the same");
        }
    }

    /// A person's first press on the link doesn't outlive a script's snapshot.
    #[test]
    fn a_scripts_snapshot_drops_a_persons_first_link_press() {
        let mut state = crate::app::new(true, None, None);
        state.confirm_48v = true;
        let _ = state.device.set_input_pair_linked(0, false);
        let _ = state.device.set_input_phantom(0, true);
        let _ = state.device.set_input_phantom(1, false);
        state.mock_snapshots[0] = Some(state.device.capture_scene());
        state.stored_snapshots[0] = true;
        let _ = crate::app::update(&mut state, Message::StereoLinkChanged(tuxmix_core::ChannelId::Input(0), true));
        assert!(crate::app::link_armed(&state), "the test's own start");
        assert_eq!(ask(&mut state, json!({"cmd": "snapshot", "n": 1}))["ok"], true);
        assert!(!crate::app::link_armed(&state));
    }

    /// A person's first 48V press on AN1, the pair linked by a script, the
    /// second press: it powered both mics (Fable).
    #[test]
    fn a_script_never_widens_a_persons_48v_press() {
        let mut state = crate::app::new(true, None, None);
        state.confirm_48v = true;
        let _ = state.device.set_input_pair_linked(0, false);
        for i in 0..2 {
            let _ = state.device.set_input_phantom(i, false);
        }
        let _ = crate::app::update(&mut state, Message::PhantomPress(0));
        assert!(crate::app::phantom_armed(&state, 0), "the test's own start");
        let r = ask(&mut state, json!({"cmd": "strip", "strip": "IN1", "action": "join"}));
        let _ = crate::app::update(&mut state, Message::PhantomPress(0));
        assert!(state.device.inputs()[0].phantom, "the person's own press");
        assert!(!state.device.inputs()[1].phantom, "48V reached AN2: {r}");
        assert_eq!(r["ok"], false, "{r}");
    }

    /// PAD and mute alone are refused as well.
    #[test]
    fn a_script_never_lifts_an2s_pad_or_mute_by_linking() {
        for pad in [true, false] {
            let mut state = crate::app::new(true, None, None);
            let _ = state.device.set_input_pair_linked(0, false);
            for i in 0..2 {
                let _ = state.device.set_input_phantom(i, false);
                let _ = state.device.set_input_pad(i, pad && i == 1);
                let _ = state.device.set_mute(tuxmix_core::ChannelId::Input(i), !pad && i == 1);
            }
            let r = ask(&mut state, json!({"cmd": "strip", "strip": "IN1", "action": "join"}));
            let b = &state.device.inputs()[1];
            assert!(if pad { b.pad } else { b.mute }, "changed on AN2 (pad {pad}): {r}");
            assert_eq!(r["ok"], false, "{r}");
        }
    }

    /// With nothing to change on AN2, a script may link the pair.
    #[test]
    fn a_script_links_an12_when_nothing_changes_on_an2() {
        let mut state = crate::app::new(true, None, None);
        let _ = state.device.set_input_pair_linked(0, false);
        for i in 0..2 {
            let _ = state.device.set_input_phantom(i, false);
        }
        assert!(crate::app::link_an12_changes(&state).is_empty(), "the test's own start");
        assert_eq!(ask(&mut state, json!({"cmd": "strip", "strip": "IN1", "action": "join"}))["ok"], true);
        assert!(state.device.input_pair_linked(0));
        assert!(!state.device.inputs()[1].phantom);
    }

    #[test]
    fn the_socket_lists_presses_and_reads_back_the_control_room() {
        let mut state = crate::app::new(true, None, None);
        let keys = ask(&mut state, json!({"cmd": "keys"}));
        assert!(keys["keys"].as_array().unwrap().iter().any(|k| k["key"] == "MONO" && k["enabled"] == true));
        let pressed = ask(&mut state, json!({"cmd": "press", "key": "mono"}));
        assert_eq!(pressed["lit"], true);
        assert_eq!(pressed["state"]["control_room"]["mono"], true);
        assert!(state.device.mono_out().is_some());
        let unknown = ask(&mut state, json!({"cmd": "press", "key": "NOPE"}));
        assert_eq!(unknown["ok"], false);
        let view = ask(&mut state, json!({"cmd": "view", "to": "matrix"}));
        assert_eq!(view["state"]["view"], "Matrix");
        assert_eq!(ask(&mut state, json!({"cmd": "bogus"}))["ok"], false);
        // The clap needs the effects running: the simulation has no loop.
        let clap = ask(&mut state, json!({"cmd": "clap"}));
        assert_eq!(clap["ok"], false);
        assert_eq!(clap["error"], "Reverb and Echo are off");
        // An effect switched; a snapshot recalled, empty slots refused.
        let fx = ask(&mut state, json!({"cmd": "fx", "unit": "echo", "on": true}));
        assert_eq!(fx["echo"], true);
        assert_eq!(ask(&mut state, json!({"cmd": "fx", "unit": "delay", "on": true}))["ok"], false);
        assert_eq!(ask(&mut state, json!({"cmd": "snapshot", "n": 9}))["ok"], false);
        assert_eq!(ask(&mut state, json!({"cmd": "snapshot", "n": 7}))["ok"], false);
    }

    #[test]
    fn the_socket_drives_and_reads_the_cat() {
        let mut state = crate::app::new(true, None, None);
        state.ui_sounds = false;
        let read = ask(&mut state, json!({"cmd": "cat_state"}));
        assert_eq!(read["ok"], true);
        assert!(read["cat"]["kind"].is_string() && read["cat"]["spots"].is_array());
        // A pick through the socket, as its menu does it.
        let girl = ask(&mut state, json!({"cmd": "cat", "action": "girl"}));
        assert_eq!(girl["ok"], true);
        assert_eq!(girl["cat"]["kind"], state.cat_kind.key());
        let nap = ask(&mut state, json!({"cmd": "cat", "action": "nap"}));
        assert_eq!(nap["cat"]["napping"], true);
        // Asleep it won't jump; a wrong name says what there is.
        let jump = ask(&mut state, json!({"cmd": "cat", "action": "jump"}));
        assert_eq!(jump["ok"], false);
        let wrong = ask(&mut state, json!({"cmd": "cat", "action": "fly"}));
        assert_eq!(wrong["ok"], false);
        assert!(wrong["error"].as_str().is_some_and(|e| e.contains("jump")));
    }
}
