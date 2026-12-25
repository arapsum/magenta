//! A single owner controls a child. Closing a view can detach from a session,
//! dropping its control always ends it, even when an agent stops reading.
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread,
    time::Duration,
};

use crate::{Launch, Transport, protocol::Protocol};

/// Inputs are scoped to the process that issued the corresponding event.
#[derive(Debug)]
pub enum Input {
    Prompt(String),
    Select { key: String, value: String },
    Answer { serial: u64, answer: Answer },
    Cancel,
    Keys(Vec<u8>),
    Resize { rows: u16, cols: u16 },
}

#[derive(Debug)]
pub enum Answer {
    AllowOnce,
    Decline,
    Text(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Choice {
    pub key: String,
    pub label: String,
    pub current: String,
    pub values: Vec<(String, String)>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Decision {
    pub serial: u64,
    pub title: String,
    pub detail: String,
    pub question: bool,
    /// Exact permitted text answers. Empty for free-form input and permissions.
    pub choices: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Event {
    Ready {
        id: String,
        resumable: bool,
        version: String,
    },
    Choices(Vec<Choice>),
    Message {
        user: bool,
        text: String,
    },
    Tool {
        id: String,
        title: String,
        state: String,
    },
    Decision(Decision),
    Resolved(u64),
    Done(&'static str),
    Notice(&'static str),
    Output(Vec<u8>),
    Exited,
}

/// Dropping the owner is equivalent to explicitly ending the session.
pub struct Control {
    finished: async_channel::Receiver<()>,
    sender: SyncSender<Packet>,
    stopping: Arc<AtomicBool>,
}

impl Control {
    /// # Errors
    /// Backpressure and disconnected sessions refuse the input immediately.
    pub fn send(&self, input: Input) -> Result<(), &'static str> {
        if self.stopping.load(Ordering::Acquire) {
            return Err("Agent is closing.");
        }
        match &input {
            Input::Prompt(text) if text.trim().is_empty() || text.len() > 256 * 1024 => {
                return Err("Enter a message under 256 KiB.");
            }
            Input::Keys(data) if data.len() > 64 * 1024 => {
                return Err("Paste under 64 KiB at a time.");
            }
            _ => {}
        }
        self.sender
            .try_send(Packet::Input(input))
            .map_err(|_| "Agent busy or disconnected. Try again.")
    }

    /// Request shutdown now and return a future that resolves once the child has been reaped.
    pub fn shutdown(&self) -> impl std::future::Future<Output = ()> + use<> {
        self.end();
        let done = self.finished.clone();
        async move {
            let _ = done.recv().await;
        }
    }

    pub fn end(&self) {
        self.stopping.store(true, Ordering::Release);
    }
}

impl Drop for Control {
    fn drop(&mut self) {
        self.end();
    }
}

/// Start one reviewed process asynchronously. The receiver is bounded. Never
/// call this on discovery, startup, or in response to an agent tool request.
#[must_use]
pub fn connect(
    launch: Launch,
    resume: Option<String>,
) -> (Control, async_channel::Receiver<Event>) {
    let (completed, finished) = async_channel::bounded(1);
    let (events, stream) = async_channel::bounded(128);
    let (sender, inbox) = mpsc::sync_channel(32);
    let stopping = Arc::new(AtomicBool::new(false));
    let worker = Worker {
        events,
        inbox,
        sender: sender.clone(),
        stopping: stopping.clone(),
    };
    thread::spawn(move || {
        let result = worker.run(&launch, resume);
        drop(completed);
        if let Err(message) = result {
            let _ = worker.events.send_blocking(Event::Notice(message));
        }
        let _ = worker.events.send_blocking(Event::Exited);
    });
    (
        Control {
            finished,
            sender,
            stopping,
        },
        stream,
    )
}

pub enum Packet {
    Input(Input),
    Line(Vec<u8>),
    Closed,
    Invalid,
}

pub struct Worker {
    pub events: async_channel::Sender<Event>,
    pub inbox: Receiver<Packet>,
    pub sender: SyncSender<Packet>,
    stopping: Arc<AtomicBool>,
}

const START_ERROR: &str = "Couldn’t start this agent. Check the executable, arguments and runtime.";
const BUSY: &str = "Agent stopped responding or sent too much data. Reconnect to continue.";
pub const POLL: Duration = Duration::from_millis(50);

impl Worker {
    pub fn running(&self) -> bool {
        !self.stopping.load(Ordering::Acquire) && !self.events.is_closed()
    }

    pub fn deliver(&self, mut event: Event) -> Result<(), &'static str> {
        // Let the renderer catch up without allowing a burst to grow memory or
        // preventing an explicit End from reaching an unresponsive child.
        for _ in 0..500 {
            match self.events.try_send(event) {
                Ok(()) => return Ok(()),
                Err(async_channel::TrySendError::Full(value)) if self.running() => {
                    event = value;
                    thread::sleep(Duration::from_millis(2));
                }
                Err(_) => break,
            }
        }
        Err(BUSY)
    }

    fn run(&self, launch: &Launch, resume: Option<String>) -> Result<(), &'static str> {
        launch
            .check()
            .map_err(|_| "The executable or checkout changed. Review it again.")?;
        if !self.running() {
            return Ok(());
        }
        if launch.profile().transport == Transport::Terminal {
            if resume.is_some() {
                return Err("Terminal sessions can’t be resumed.");
            }
            return crate::terminal::run(self, launch).map_err(|()| START_ERROR);
        }
        let mut command = Command::new(launch.executable());
        command
            .args(&launch.profile().arguments)
            .env_clear()
            .envs(launch.environment())
            .current_dir(launch.folder())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt as _;
            command.process_group(0);
        }
        let mut child = command.spawn().map_err(|_| START_ERROR)?;
        let output = child.stdout.take().expect("piped stdout");
        let input = child.stdin.take().expect("piped stdin");
        let sender = self.sender.clone();
        thread::spawn(move || read_frames(output, &sender));
        let writer = self.writer(input);
        let result = self.drive(Protocol::new(launch, resume), &writer);
        terminate_group(child.id());
        let _ = child.kill();
        let _ = child.wait();
        result
    }

    pub fn writer(&self, mut stdin: impl Write + Send + 'static) -> SyncSender<Vec<u8>> {
        let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(32);
        let sender = self.sender.clone();
        thread::spawn(move || {
            while let Ok(bytes) = rx.recv() {
                if stdin
                    .write_all(&bytes)
                    .and_then(|()| stdin.flush())
                    .is_err()
                {
                    let _ = sender.send(Packet::Closed);
                    break;
                }
            }
        });
        tx
    }

    fn drive(
        &self,
        mut protocol: Protocol,
        writer: &SyncSender<Vec<u8>>,
    ) -> Result<(), &'static str> {
        while self.running() {
            for message in protocol.outbox.drain(..) {
                let mut data = message.to_string().into_bytes();
                data.push(b'\n');
                writer.try_send(data).map_err(|_| BUSY)?;
            }
            for event in protocol.events.drain(..) {
                self.deliver(event)?;
            }
            protocol.check_timeout()?;
            match self.inbox.recv_timeout(POLL) {
                Ok(Packet::Input(input)) => protocol.input(input)?,
                Ok(Packet::Line(bytes)) => protocol.receive(&bytes)?,
                Ok(Packet::Invalid) => {
                    return Err("Invalid or oversized agent message. Check the protocol.");
                }
                Ok(Packet::Closed) => {
                    return Err("Agent disconnected. Check CLI sign-in and the selected protocol.");
                }
                Err(mpsc::RecvTimeoutError::Timeout) => (),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        Ok(())
    }
}

fn read_frames(stdout: impl io::Read, sender: &SyncSender<Packet>) {
    const MAX: u64 = 1024 * 1024;
    let mut reader = BufReader::new(stdout);
    loop {
        let mut bytes = vec![];
        match reader.by_ref().take(MAX + 1).read_until(b'\n', &mut bytes) {
            Err(_) | Ok(0) => break,
            Ok(n) if n as u64 > MAX => {
                let _ = sender.send(Packet::Invalid);
                return;
            }
            Ok(_) => {
                if !bytes.iter().all(u8::is_ascii_whitespace)
                    && sender.send(Packet::Line(bytes)).is_err()
                {
                    return;
                }
            }
        }
    }
    let _ = sender.send(Packet::Closed);
}

pub fn terminate_group(pid: u32) {
    #[cfg(unix)]
    {
        use rustix::process::{Pid, Signal, kill_process_group};
        if let Ok(id) = i32::try_from(pid)
            && let Some(group) = Pid::from_raw(id)
        {
            let _ = kill_process_group(group, Signal::KILL);
        }
    }
    #[cfg(not(unix))]
    let _ = pid;
}
