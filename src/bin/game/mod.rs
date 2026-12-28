//! Game metadata shared by the loader, the host and the menu.

use embedded_sdmmc::ShortFileName;
use heapless::String;
use serde::Deserialize;

/// Maximum number of games discoverable on the SD card.
pub const MAX_GAMES: usize = 8;

/// Signal returned by a game's `update` export to the app state machine.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Continue,
    ExitToMenu,
}

/// Human-facing information for a discovered game.
pub struct GameManifest {
    pub title: String<32>,
    /// Module name or path relative to the game's directory.
    pub wasm: String<64>,
    /// Directory the manifest was found in, used to resolve `wasm`.
    pub dir: ShortFileName,
}

/// The on-card `MANIFEST.JSN` payload, before it is tied to its directory.
#[derive(Deserialize)]
pub struct RawManifest {
    pub title: String<32>,
    pub wasm: String<64>,
}
