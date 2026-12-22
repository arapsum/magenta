//! Project-specific instructions authored by the user in Magenta.

use std::path::Path;

use crate::StorageError;

pub const MAX_PROJECT_INSTRUCTION_BYTES: usize = 8 * 1024;

/// Private local instructions keyed by the canonical project root. Run on
/// a background worker. Empty text represents an unconfigured project.
pub trait ProjectInstructionStore: Send + Sync {
    /// # Errors
    /// Returns an error if the saved instructions cannot be read safely.
    fn load_instructions(&self, root: &Path) -> Result<String, StorageError>;

    /// Atomically replace the instructions only if the saved text matches
    /// the snapshot that was opened in the editor.
    ///
    /// # Errors
    /// Returns an error for invalid text, conflicting edits or a failed write.
    fn save_instructions(
        &self,
        root: &Path,
        expected: &str,
        text: &str,
    ) -> Result<(), StorageError>;
}
