use std::fs::File;
use std::path::Path;

use super::DiskRoom;
use crate::rooms::storage::PrivateDirectory;
use crate::rooms::{RoomError, is_hex};

const MAX_STATE_BYTES: usize = 16 * 1024 * 1024;

pub(in crate::rooms) struct RoomFile {
    directory: PrivateDirectory,
    name: String,
    _lock: File,
}

impl RoomFile {
    pub(in crate::rooms) fn open(profile: &Path, room_id: &str) -> Result<Self, RoomError> {
        if !is_hex(room_id, 32) {
            return Err(RoomError::Invalid);
        }
        let directory =
            PrivateDirectory::open(profile, "rooms", true)?.ok_or(RoomError::Storage)?;
        let lock = directory.lock(&format!("{room_id}.lock"))?;
        Ok(Self {
            directory,
            name: format!("{room_id}.json"),
            _lock: lock,
        })
    }

    pub(in crate::rooms) fn load(&self, room_id: &str) -> Result<DiskRoom, RoomError> {
        let bytes = self
            .directory
            .read(&self.name, MAX_STATE_BYTES)?
            .ok_or(RoomError::Storage)?;
        let state: DiskRoom = serde_json::from_slice(&bytes).map_err(|_| RoomError::Storage)?;
        if state.format != 1
            || state.room_id != room_id
            || !state.endpoint.ip().is_loopback()
            || state.endpoint.port() == 0
        {
            return Err(RoomError::Storage);
        }
        Ok(state)
    }

    pub(in crate::rooms) fn save(&self, state: &DiskRoom) -> Result<(), RoomError> {
        let bytes = serde_json::to_vec(state).map_err(|_| RoomError::Storage)?;
        if bytes.len() > MAX_STATE_BYTES {
            return Err(RoomError::Limit);
        }
        self.directory.write(&self.name, &bytes)
    }
}
