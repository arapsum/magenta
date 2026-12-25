//! A real controlling terminal with bounded output. VT parsing is confined to
//! the in-memory screen. There is no OSC handler for the clipboard or URLs.
use std::{io::Read as _, sync::mpsc::RecvTimeoutError, thread};

use portable_pty::{CommandBuilder, PtySize, native_pty_system};

use crate::{
    Event, Input, Launch,
    session::{POLL, Packet, Worker, terminate_group},
};

pub use vt100::{Color, Parser, Screen};

/// Screen replies for full-screen CLIs that probe the cursor and terminal
/// during startup. No clipboard, device identity or host data is exposed.
#[derive(Default)]
pub struct Replies(Vec<u8>);

impl Replies {
    /// Drain the replies for one block of terminal output.
    pub fn take(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.0)
    }

    fn push(&mut self, bytes: &[u8]) {
        if self.0.len() + bytes.len() <= 4096 {
            self.0.extend_from_slice(bytes);
        }
    }
}

impl vt100::Callbacks for Replies {
    fn unhandled_csi(
        &mut self,
        screen: &mut Screen,
        prefix: Option<u8>,
        intermediate: Option<u8>,
        params: &[&[u16]],
        code: char,
    ) {
        if prefix.is_some() || intermediate.is_some() {
            return;
        }
        match (code, params) {
            ('n', [[6]]) => {
                let (row, col) = screen.cursor_position();
                self.push(format!("\x1b[{};{}R", row + 1, col + 1).as_bytes());
            }
            ('n', [[5]]) => self.push(b"\x1b[0n"),
            ('c', [] | [[0]]) => self.push(b"\x1b[?1;2c"),
            _ => (),
        }
    }

    fn unhandled_osc(&mut self, _: &mut Screen, params: &[&[u8]]) {
        match params {
            [b"10", b"?"] => self.push(b"\x1b]10;rgb:e5e5/e5e5/eaea\x1b\\"),
            [b"11", b"?"] => self.push(b"\x1b]11;rgb:1212/1212/1616\x1b\\"),
            _ => (),
        }
    }
}

/// The interactive screen used by a Magenta terminal session.
#[must_use]
pub fn display() -> Parser<Replies> {
    Parser::new_with_callbacks(
        Parser::DEFAULT_ROWS,
        Parser::DEFAULT_COLS,
        2000,
        Replies::default(),
    )
}

pub(crate) fn run(worker: &Worker, launch: &Launch) -> Result<(), ()> {
    let pty = native_pty_system().openpty(size(24, 80)).map_err(|_| ())?;
    let mut cmd = CommandBuilder::new(launch.executable());
    cmd.args(&launch.profile().arguments);
    cmd.cwd(launch.folder());
    cmd.env_clear();
    for (key, value) in launch.environment() {
        cmd.env(key, value);
    }
    let mut reader = pty.master.try_clone_reader().map_err(|_| ())?;
    let writer = worker.writer(pty.master.take_writer().map_err(|_| ())?);
    let mut child = pty.slave.spawn_command(cmd).map_err(|_| ())?;
    drop(pty.slave);
    let sender = worker.sender.clone();
    thread::spawn(move || {
        let mut buffer = [0_u8; 8192];
        while let Ok(n) = reader.read(&mut buffer) {
            if n == 0 || sender.send(Packet::Line(buffer[..n].to_vec())).is_err() {
                break;
            }
        }
        let _ = sender.send(Packet::Closed);
    });
    let _ = worker.events.try_send(Event::Ready {
        id: String::new(),
        resumable: false,
        version: String::new(),
    });
    while worker.running() {
        match worker.inbox.recv_timeout(POLL) {
            Ok(Packet::Line(data)) => {
                if worker.deliver(Event::Output(data)).is_err() {
                    break;
                }
            }
            Ok(Packet::Input(Input::Keys(bytes))) => {
                if writer.try_send(bytes).is_err() {
                    break;
                }
            }
            Ok(Packet::Input(Input::Resize { rows, cols })) => {
                if pty.master.resize(size(rows, cols)).is_err() {
                    break;
                }
            }
            Ok(Packet::Input(_)) | Err(RecvTimeoutError::Timeout) => (),
            _ => break,
        }
    }
    if let Some(pid) = child.process_id() {
        terminate_group(pid);
    }
    let _ = child.kill();
    let _ = child.wait();
    Ok(())
}

fn size(rows: u16, cols: u16) -> PtySize {
    PtySize {
        rows: rows.clamp(2, 120),
        cols: cols.clamp(10, 300),
        ..PtySize::default()
    }
}
