//! a thread that keeps the pipe to Discord, so the game never waits on it, and comes back to it when Discord restarts

use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use serde_json::{json, Value};

use super::pipe::{self, Pipe};

/// how often a Discord that isn't running is looked for again
const RETRY: Duration = Duration::from_secs(5);
/// how often the pipe is looked at for what Discord says
const LISTEN: Duration = Duration::from_millis(100);

enum Ask {
    Activity(Option<Value>),
    Answer { user: String, yes: bool },
}

/// what Discord tells the game
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    /// the player took an invite, or was let in, w/ the room's secret
    Join(String),
    /// a friend asks to join the player's room
    Request { user: String, name: String },
}

pub struct Link {
    to: Sender<Ask>,
    from: Receiver<Heard>,
}

impl Link {
    pub fn start(app: String) -> Link {
        let (to, asks) = channel();
        let (tell, from) = channel();
        let started = std::thread::Builder::new().name("discord".into()).spawn(move || keep(&app, &asks, &tell));
        if let Err(error) = started {
            log::warn!("no Discord, {error}");
        }
        Link { to, from }
    }

    /// what the player's friends see, none for nothing
    pub fn show(&self, activity: Option<Value>) {
        let _ = self.to.send(Ask::Activity(activity));
    }

    /// lets the friend who asked in, or not
    pub fn answer(&self, user: String, yes: bool) {
        let _ = self.to.send(Ask::Answer { user, yes });
    }

    pub fn heard(&self) -> Option<Heard> {
        self.from.try_recv().ok()
    }
}

/// the game closed its end, and the thread goes
struct Gone;

fn keep(app: &str, asks: &Receiver<Ask>, tell: &Sender<Heard>) {
    let mut shown = None;
    let mut refused = false;
    loop {
        if let Some(mut pipe) = connect(app, &mut refused) {
            log::info!("talking to Discord");
            match serve(&mut pipe, asks, tell, &mut shown) {
                Ok(Gone) => return,
                Err(error) => log::info!("Discord went away, {error}"),
            }
        }
        // what the game wants shown is kept for when Discord comes back
        loop {
            match asks.recv_timeout(RETRY) {
                Ok(Ask::Activity(activity)) => shown = activity,
                Ok(Ask::Answer { .. }) => {}
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}

/// the pipe to Discord, past its handshake and listening for joins; a handshake refused is told once, not each retry
fn connect(app: &str, refused: &mut bool) -> Option<Pipe> {
    let mut pipe = Pipe::open()?;
    pipe.send(pipe::HANDSHAKE, &json!({ "v": 1, "client_id": app })).ok()?;
    let (op, ready) = pipe.receive().ok()?;
    if op != pipe::FRAME || ready["evt"] != "READY" {
        if !std::mem::replace(refused, true) {
            log::warn!("Discord didn't take the handshake, {}", ready["message"].as_str().unwrap_or("no reason given"));
        }
        return None;
    }
    for (nonce, event) in ["ACTIVITY_JOIN", "ACTIVITY_JOIN_REQUEST"].iter().enumerate() {
        pipe.send(pipe::FRAME, &json!({ "cmd": "SUBSCRIBE", "evt": event, "args": {}, "nonce": format!("subscribe {nonce}") })).ok()?;
    }
    Some(pipe)
}

fn serve(pipe: &mut Pipe, asks: &Receiver<Ask>, tell: &Sender<Heard>, shown: &mut Option<Value>) -> std::io::Result<Gone> {
    let mut nonce = 0u64;
    let mut command = |pipe: &mut Pipe, cmd: &str, args: Value| {
        nonce += 1;
        pipe.send(pipe::FRAME, &json!({ "cmd": cmd, "args": args, "nonce": nonce.to_string() }))
    };
    command(pipe, "SET_ACTIVITY", activity_args(shown.as_ref()))?;
    loop {
        match asks.recv_timeout(LISTEN) {
            Ok(Ask::Activity(activity)) => {
                *shown = activity;
                command(pipe, "SET_ACTIVITY", activity_args(shown.as_ref()))?;
            }
            Ok(Ask::Answer { user, yes }) => {
                let cmd = if yes { "SEND_ACTIVITY_JOIN_INVITE" } else { "CLOSE_ACTIVITY_REQUEST" };
                command(pipe, cmd, json!({ "user_id": user }))?;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(Gone),
        }
        while pipe.waiting()? {
            let (op, frame) = pipe.receive()?;
            match op {
                pipe::PING => pipe.send(pipe::PONG, &frame)?,
                pipe::CLOSE => return Err(std::io::ErrorKind::ConnectionAborted.into()),
                _ => {
                    if let Some(heard) = heard(&frame) {
                        let _ = tell.send(heard);
                    }
                }
            }
        }
    }
}

fn activity_args(activity: Option<&Value>) -> Value {
    match activity {
        Some(activity) => json!({ "pid": std::process::id(), "activity": activity }),
        None => json!({ "pid": std::process::id() }),
    }
}

/// what a frame from Discord tells the game, if anything; its errors go to the log, never a secret
fn heard(frame: &Value) -> Option<Heard> {
    match frame["evt"].as_str()? {
        "ACTIVITY_JOIN" => Some(Heard::Join(frame["data"]["secret"].as_str()?.to_owned())),
        "ACTIVITY_JOIN_REQUEST" => {
            let user = &frame["data"]["user"];
            let name = user["global_name"].as_str().or(user["username"].as_str()).unwrap_or("A friend");
            Some(Heard::Request { user: user["id"].as_str()?.to_owned(), name: name.to_owned() })
        }
        "ERROR" => {
            log::warn!("Discord: {}", frame["data"]["message"].as_str().unwrap_or("an error"));
            None
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_and_requests_are_read_from_discords_frames() {
        let join = json!({ "cmd": "DISPATCH", "evt": "ACTIVITY_JOIN", "data": { "secret": "a b c" } });
        assert_eq!(heard(&join), Some(Heard::Join("a b c".into())));
        let request = json!({ "cmd": "DISPATCH", "evt": "ACTIVITY_JOIN_REQUEST", "data": { "user": { "id": "42", "username": "link" } } });
        assert_eq!(heard(&request), Some(Heard::Request { user: "42".into(), name: "link".into() }));
        assert_eq!(heard(&json!({ "cmd": "SET_ACTIVITY", "evt": null, "data": {} })), None);
    }
}
