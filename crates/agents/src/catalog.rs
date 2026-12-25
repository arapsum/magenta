//! Resolve installed executables without invoking them. Revalidate the
//! selected installation and checkout when the user confirms a launch.
use std::{
    env, io,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use serde::{Deserialize, Serialize};

/// How Magenta communicates with the external process.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Transport {
    Acp,
    Codex,
    Terminal,
}

impl Transport {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Acp => "ACP",
            Self::Codex => "App Server",
            Self::Terminal => "Terminal",
        }
    }
}

/// Arguments are distinct OS arguments. No command line or shell is involved.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub name: String,
    pub program: PathBuf,
    pub arguments: Vec<String>,
    pub transport: Transport,
}

/// Local installation or project validation failed before launch.
#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    #[error("Choose a name, an absolute executable path and short, separate arguments.")]
    Invalid,
    #[error("Executable unavailable. Install the agent or choose its full path.")]
    Missing,
    #[error("Choose an existing project folder.")]
    Folder,
    #[error("The executable or project folder changed. Review the new location before starting.")]
    Changed,
    #[error("Couldn’t start this agent. Check the executable and its runtime.")]
    Spawn,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Identity {
    path: PathBuf,
    device: u64,
    inode: u64,
    stamp: Option<u128>,
}

impl Identity {
    fn read(path: &Path, directory: bool) -> io::Result<Self> {
        let path = path.canonicalize()?;
        let meta = path.metadata()?;
        if (directory && !meta.is_dir()) || (!directory && !meta.is_file()) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        #[cfg(unix)]
        let (device, inode) = {
            use std::os::unix::fs::MetadataExt as _;
            if !directory && meta.mode() & 0o111 == 0 {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            (meta.dev(), meta.ino())
        };
        #[cfg(not(unix))]
        let (device, inode) = (0, 0);
        let stamp = if directory {
            None
        } else {
            Some(
                meta.modified()?
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos(),
            )
        };
        Ok(Self {
            path,
            device,
            inode,
            stamp,
        })
    }
}

fn search_path() -> Vec<PathBuf> {
    let mut dirs = env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .filter(|path| path.is_absolute())
        .collect::<Vec<_>>();
    if let Some(home) = env::home_dir() {
        for suffix in [".local/bin", ".cargo/bin", ".bun/bin", ".npm-global/bin"] {
            let extra = home.join(suffix);
            if !dirs.contains(&extra) {
                dirs.push(extra);
            }
        }
    }
    dirs
}

impl Profile {
    #[must_use]
    pub fn valid(&self) -> bool {
        let clean = |value: &str| !value.chars().any(char::is_control);
        !self.name.trim().is_empty()
            && self.name.len() <= 80
            && clean(&self.name)
            && self
                .program
                .to_str()
                .is_some_and(|p| !p.is_empty() && p.len() <= 4096 && clean(p))
            && self.arguments.len() <= 32
            && self
                .arguments
                .iter()
                .all(|arg| arg.len() <= 1024 && clean(arg))
    }

    /// Return the resolved executable. Never look in the current checkout
    /// through an empty or relative PATH entry.
    #[must_use]
    pub fn locate(&self) -> Option<PathBuf> {
        if !self.valid() {
            return None;
        }
        if self.program.is_absolute() {
            return Identity::read(&self.program, false).ok().map(|id| id.path);
        }
        if self.program.components().count() != 1 {
            return None;
        }
        search_path().iter().find_map(|dir| {
            Identity::read(&dir.join(&self.program), false)
                .ok()
                .map(|id| id.path)
        })
    }

    /// # Errors
    /// The program or directory is missing, invalid or cannot be resolved.
    pub fn prepare(&self, folder: &Path) -> Result<Launch, LaunchError> {
        if !self.valid() {
            return Err(LaunchError::Invalid);
        }
        if !folder.is_absolute()
            || folder
                .to_str()
                .is_none_or(|p| p.chars().any(char::is_control))
        {
            return Err(LaunchError::Folder);
        }
        let directory = Identity::read(folder, true).map_err(|_| LaunchError::Folder)?;
        let executable = self.locate().ok_or(LaunchError::Missing)?;
        let binary = Identity::read(&executable, false).map_err(|_| LaunchError::Missing)?;
        Ok(Launch {
            profile: self.clone(),
            directory,
            binary,
        })
    }
}

/// The concrete command and project presented for one trust decision.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Launch {
    profile: Profile,
    directory: Identity,
    binary: Identity,
}

impl Launch {
    #[must_use]
    pub const fn profile(&self) -> &Profile {
        &self.profile
    }
    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.directory.path
    }
    #[must_use]
    pub fn executable(&self) -> &Path {
        &self.binary.path
    }

    /// Recheck that the reviewed locations are unchanged.
    /// # Errors
    /// Returns an error if the executable or checkout changed.
    pub fn check(&self) -> Result<(), LaunchError> {
        if &self.profile.prepare(self.folder())? != self {
            return Err(LaunchError::Changed);
        }
        Ok(())
    }

    /// Environment that will be passed to the reviewed process.
    #[must_use]
    pub fn environment(&self) -> Vec<(String, std::ffi::OsString)> {
        // Agent-owned credentials and configuration live in its own home.
        // Do not forward arbitrary parent environment variables or tokens.
        let mut vars: Vec<_> = [
            "HOME",
            "USER",
            "LOGNAME",
            "SHELL",
            "LANG",
            "LC_ALL",
            "LC_CTYPE",
            "XDG_CONFIG_HOME",
            "XDG_DATA_HOME",
            "XDG_RUNTIME_DIR",
            "XDG_CACHE_HOME",
            "XDG_STATE_HOME",
            "DISPLAY",
            "WAYLAND_DISPLAY",
            "DBUS_SESSION_BUS_ADDRESS",
            "CODEX_HOME",
            "SYSTEMROOT",
            "USERPROFILE",
            "APPDATA",
            "LOCALAPPDATA",
        ]
        .into_iter()
        .filter_map(|key| env::var_os(key).map(|v| (key.to_owned(), v)))
        .collect();
        let paths = search_path()
            .into_iter()
            .filter(|entry| !entry.starts_with(self.folder()));
        if let Ok(value) = env::join_paths(paths) {
            vars.push(("PATH".into(), value));
        }
        vars.push((
            "TERM".into(),
            if self.profile.transport == Transport::Terminal {
                "xterm-256color".into()
            } else {
                "dumb".into()
            },
        ));
        if self.profile.program == Path::new("codex-acp") {
            vars.push(("INITIAL_AGENT_MODE".into(), "read-only".into()));
        }
        vars
    }
}

/// Built-ins are descriptions only. Missing software is never installed or
/// downloaded as a side effect of opening a project.
#[must_use]
pub fn builtins() -> Vec<Profile> {
    use Transport::{Acp, Codex, Terminal};
    let profiles: &[(&str, &str, &[&str], Transport)] = &[
        ("Codex", "codex-acp", &[], Acp),
        ("Codex", "codex", &["app-server"], Codex),
        (
            "Oh My Pi",
            "omp",
            &["acp", "--approval-mode", "always-ask"],
            Acp,
        ),
        ("OpenCode", "opencode", &["acp"], Acp),
        ("Claude Agent", "claude-agent-acp", &[], Acp),
        ("Gemini CLI", "gemini", &["--acp"], Acp),
        ("Pi", "pi-acp", &[], Acp),
        ("Codex", "codex", &[], Terminal),
        ("Oh My Pi", "omp", &[], Terminal),
        ("Claude Code", "claude", &[], Terminal),
        ("OpenCode", "opencode", &[], Terminal),
        ("Gemini CLI", "gemini", &[], Terminal),
        ("Pi", "pi", &[], Terminal),
    ];
    profiles
        .iter()
        .map(|&(name, program, args, transport)| Profile {
            name: name.into(),
            program: program.into(),
            arguments: args.iter().map(|s| (*s).into()).collect(),
            transport,
        })
        .collect()
}
