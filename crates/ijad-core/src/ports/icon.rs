//! Hexagonal port abstracting Windows Shell icon extraction
//! (`IShellItemImageFactory`, `IShellLinkW`, `FOLDERID_AppsFolder`).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::domain::error::CoreResult;
use crate::domain::model::FileAttributes;

/// Source identifier for an icon or thumbnail extraction query.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum IconTarget {
    /// Filesystem path (`.exe`, `.lnk`, folder, or document).
    FilePath(PathBuf),
    /// Microsoft Store / MSIX AUMID (`FOLDERID_AppsFolder`).
    Aumid(String),
}

/// Icon extraction parameters enforcing OneDrive anti-hydration rules.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct IconQuery {
    /// Target file path or MSIX AUMID.
    pub target: IconTarget,
    /// Desired square edge length in physical pixels (typically `32..=256`).
    pub size_px: u32,
    /// Prefer unplated Store assets (`unplated` / `lightunplated`) for glass docks.
    pub prefer_unplated: bool,
    /// When `true`, restrict strictly to cached thumbnails or shell icons
    /// (`SIIGBF_INCACHEONLY` / `SIIGBF_ICONONLY`) — mandatory for cloud-only files.
    pub cache_only: bool,
}

impl IconQuery {
    /// Builds a query for a filesystem entry, automatically enforcing
    /// `cache_only = true` whenever OneDrive/offline attributes are present.
    #[must_use]
    pub fn for_file(path: PathBuf, size_px: u32, attributes: FileAttributes) -> Self {
        Self {
            target: IconTarget::FilePath(path),
            size_px,
            prefer_unplated: false,
            cache_only: attributes.is_cloud_only(),
        }
    }

    /// Builds a query for a Microsoft Store / MSIX AUMID prioritizing unplated assets.
    #[must_use]
    pub fn for_aumid(aumid: String, size_px: u32) -> Self {
        Self {
            target: IconTarget::Aumid(aumid),
            size_px,
            prefer_unplated: true,
            cache_only: false,
        }
    }
}

/// Decoded premultiplied BGRA8 icon bitmap returned by [`IconProvider`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconBitmap {
    /// Width in physical pixels.
    pub width: u32,
    /// Height in physical pixels.
    pub height: u32,
    /// Premultiplied `BGRA8` pixel buffer (`width * height * 4` bytes).
    pub bgra8_premultiplied: Vec<u8>,
    /// Indicates whether the bitmap was satisfied strictly from cache / icon-only.
    pub from_cache_only: bool,
}

/// Hexagonal port abstracting Windows Shell icon extraction
/// (`IShellItemImageFactory`, `IShellLinkW`, `FOLDERID_AppsFolder`).
pub trait IconProvider: Send + Sync {
    /// Extracts a high-DPI icon or cached thumbnail bitmap.
    fn load_icon(&self, query: &IconQuery) -> CoreResult<IconBitmap>;
}
