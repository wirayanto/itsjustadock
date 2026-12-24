//! Hexagonal port abstracting Shell file mutations (`IFileOperation`),
//! non-hydrating directory enumeration, and application activation.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::domain::error::CoreResult;
use crate::domain::model::FileAttributes;

/// Metadata for a desktop or Folder Portal filesystem entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    /// Full filesystem path.
    pub path: PathBuf,
    /// Display filename.
    pub name: String,
    /// File size in bytes (`0` for directories).
    pub size_bytes: u64,
    /// Last modification timestamp in UTC seconds since Unix epoch, if known.
    pub modified_epoch_secs: Option<i64>,
    /// Win32 attributes (including OneDrive cloud-only flags).
    pub attributes: FileAttributes,
    /// Whether the item originates from `FOLDERID_PublicDesktop`.
    pub is_public_desktop: bool,
}

/// Deletion mode routed through COM `IFileOperation`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeleteMode {
    /// Move to Recycle Bin with Explorer `Ctrl+Z` undo support (`FOFX_RECYCLEONDELETE`).
    RecycleBin,
    /// Permanently delete (`Shift+Del`).
    Permanent,
}

/// Target application or document launched from the Dock or Desktop Zones.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LaunchTarget {
    /// Classic Win32 executable, `.lnk`, folder, or document path.
    Path {
        /// Filesystem path to open or execute.
        path: PathBuf,
        /// Optional command-line arguments (e.g., Drop-to-Open document paths).
        args: Vec<String>,
    },
    /// Microsoft Store / MSIX Application User Model ID (`IApplicationActivationManager`).
    Aumid {
        /// Full AUMID (e.g., `Microsoft.WindowsTerminal_8wekyb3d8bbwe!App`).
        aumid: String,
        /// Optional activation argument string.
        arguments: Option<String>,
    },
}

/// Request to launch an application or open a document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchRequest {
    /// Target executable, document, or MSIX AUMID.
    pub target: LaunchTarget,
    /// Request UAC elevation (`runas` verb for Win32 targets).
    pub elevated: bool,
    /// Optional working directory override.
    pub working_dir: Option<PathBuf>,
}

/// Hexagonal port abstracting Shell file mutations (`IFileOperation`),
/// non-hydrating directory enumeration, and application activation.
pub trait FileOps: Send + Sync {
    /// Lists entries inside `dir` without opening file contents or hydrating
    /// OneDrive cloud-only placeholders.
    fn list_directory(&self, dir: &Path) -> CoreResult<Vec<FileEntry>>;

    /// Moves one or more items into `destination_dir` via COM `IFileOperation`.
    fn move_items(&self, sources: &[PathBuf], destination_dir: &Path) -> CoreResult<()>;

    /// Copies one or more items into `destination_dir` via COM `IFileOperation`.
    fn copy_items(&self, sources: &[PathBuf], destination_dir: &Path) -> CoreResult<()>;

    /// Renames `source` to `new_name` via COM `IFileOperation` and returns the new path.
    fn rename_item(&self, source: &Path, new_name: &str) -> CoreResult<PathBuf>;

    /// Deletes one or more items via COM `IFileOperation` (Recycle Bin or permanent).
    fn delete_items(&self, targets: &[PathBuf], mode: DeleteMode) -> CoreResult<()>;

    /// Launches a Win32 path or activates a Microsoft Store / MSIX AUMID.
    fn launch(&self, request: &LaunchRequest) -> CoreResult<()>;
}
