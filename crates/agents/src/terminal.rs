//! A real controlling terminal with bounded output. VT parsing is confined to
//! the in-memory screen. There is no OSC handler for the clipboard or URLs.
use std::{io::Read as _, sync::mpsc::RecvTimeoutError, thread};

use portable_pty::{CommandBuilder, PtySize, native_pty_system};

use crate::{
    Event, Input, Launch,
    session::{POLL, Packet, Worker, terminate_group},
};

pub use vt100::{Color, Parser, Screen};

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
