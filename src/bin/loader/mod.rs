//! SD-card game discovery.
//!
//! The convention is one directory per game inside the FAT volume's `games`
//! folder, using MS-DOS 8.3 names because the firmware only speaks short file
//! names:
//!
//! ```text
//! /games/snake/MANIFEST.JSN
//! /games/snake/SNAKE.WSM
//! /games/chess/MANIFEST.JSN
//! /games/chess/CHESS.WSM
//! ```
//!
//! `MANIFEST.JSN` is a small JSON object `{"id", "title", "wasm"}`. `wasm` is
//! the module's name (or a nested path) inside the game's own directory, e.g.
//! `"SNAKE.WSM"`. Hand-written manifests that repeat the directory prefix
//! (`"snake/SNAKE.WSM"`) also work: such a path is retried relative to the
//! `games` directory when the game-directory lookup fails.

use alloc::vec::Vec;
use core::ops::ControlFlow;
use defmt::error;

use embedded_sdmmc::{BlockDevice, Directory, File, Mode, ShortFileName, TimeSource};
use heapless::Vec as HVec;

use crate::game::{GameManifest, MAX_GAMES, RawManifest};

/// Upper bound for a single compiled game module. Games must fit comfortably in
/// the reclaimed heap; 64 KiB is a generous starting budget.
pub const MAX_WASM_BYTES: usize = 64 * 1024;

#[derive(Debug, defmt::Format)]
pub enum LoadError {
    Sd,
    BadManifest,
    Json,
    WasmTooLarge,
    TooManyGames,
}

pub fn discover<D, T, const MD: usize, const MF: usize, const MV: usize>(
    root: &Directory<'_, D, T, MD, MF, MV>,
) -> Result<Vec<GameManifest>, LoadError>
where
    D: BlockDevice,
    T: TimeSource,
{
    let mut games = Vec::<GameManifest>::new();

    // Collect directory names first; we cannot open a sub-directory inside the
    // `iterate_dir` callback without fighting the borrow checker.
    let mut dirs = HVec::<ShortFileName, 16>::new();
    let _ = root.iterate_dir(|entry| {
        if entry.attributes.is_directory()
            && entry.name != ShortFileName::this_dir()
            && entry.name != ShortFileName::parent_dir()
        {
            let _ = dirs.push(entry.name);
        }
        ControlFlow::Continue(())
    });

    for name in dirs.iter() {
        let dir = match root.open_dir(*name) {
            Ok(dir) => dir,
            Err(_) => {
                error!("cannot open game directory {}", defmt::Display2Format(name));
                continue;
            }
        };

        // 8.3 name on hand-formatted cards, long name from `games/build.sh`.
        let manifest_bytes = match read_file_to_vec(&dir, "MANIFEST.JSN", 512)
            .or_else(|_| read_file_to_vec(&dir, "manifest.json", 512))
        {
            Ok(b) => b,
            Err(e) => {
                error!("error: {:?}", e);
                continue;
            }
        };
        let Ok(manifest) = parse_manifest(&manifest_bytes, *name) else {
            continue;
        };

        if games.len() >= MAX_GAMES {
            return Err(LoadError::TooManyGames);
        }

        games.push(manifest);
    }

    Ok(games)
}

fn parse_manifest(bytes: &[u8], dir: ShortFileName) -> Result<GameManifest, LoadError> {
    let text = core::str::from_utf8(bytes).map_err(|_| LoadError::BadManifest)?;
    let (manifest, _) =
        serde_json_core::from_str::<RawManifest>(text).map_err(|_| LoadError::Json)?;
    Ok(GameManifest {
        title: manifest.title,
        wasm: manifest.wasm,
        dir,
    })
}

/// Open `name` read-only, accepting either an 8.3 short name or a long name.
///
/// [`Directory::open_file_in_dir`] only understands 8.3 names, so files such as
/// `manifest.json` (four-letter extension) are unreachable through it and need
/// the long-name lookup as a fallback.
fn open_read_only<'a, D, T, const MD: usize, const MF: usize, const MV: usize>(
    dir: &Directory<'a, D, T, MD, MF, MV>,
    name: &str,
) -> Result<File<'a, D, T, MD, MF, MV>, LoadError>
where
    D: BlockDevice,
    T: TimeSource,
{
    dir.open_file_in_dir(name, Mode::ReadOnly)
        .or_else(|_| dir.open_long_name_file_in_dir(name, Mode::ReadOnly))
        .map_err(|_| LoadError::Sd)
}

/// Read the module of a discovered game into memory.
pub fn read_game_wasm<D, T, const MD: usize, const MF: usize, const MV: usize>(
    games_dir: &Directory<'_, D, T, MD, MF, MV>,
    game: &GameManifest,
    max: usize,
) -> Result<Vec<u8>, LoadError>
where
    D: BlockDevice,
    T: TimeSource,
{
    // Normal form: resolved inside the game's own directory.
    let dir = games_dir.open_dir(game.dir).map_err(|_| LoadError::Sd)?;
    if let Ok(bytes) = read_file_at_path(&dir, game.wasm.as_str(), max) {
        return Ok(bytes);
    }
    // Hand-written manifests may spell the path from the `games` folder instead
    // (`"snake/SNAKE.WSM"`), so retry from there before giving up.
    read_file_at_path(games_dir, game.wasm.as_str(), max)
}

/// Read a file by relative path, walking `/`- or `\`-separated components.
fn read_file_at_path<D, T, const MD: usize, const MF: usize, const MV: usize>(
    dir: &Directory<'_, D, T, MD, MF, MV>,
    path: &str,
    max: usize,
) -> Result<Vec<u8>, LoadError>
where
    D: BlockDevice,
    T: TimeSource,
{
    let path = path.trim_matches(is_separator);
    match path.split_once(is_separator) {
        None => read_file_to_vec(dir, path, max),
        Some((component, rest)) => {
            let sub = dir.open_dir(component).map_err(|_| LoadError::Sd)?;
            read_file_at_path(&sub, rest, max)
        }
    }
}

fn is_separator(c: char) -> bool {
    c == '/' || c == '\\'
}

pub fn read_file_to_vec<D, T, const MD: usize, const MF: usize, const MV: usize>(
    dir: &Directory<'_, D, T, MD, MF, MV>,
    name: &str,
    max: usize,
) -> Result<Vec<u8>, LoadError>
where
    D: BlockDevice,
    T: TimeSource,
{
    let file = open_read_only(dir, name)?;

    let mut data = Vec::<u8>::new();
    let mut buffer = [0u8; 256];
    while !file.is_eof() {
        let n = file.read(&mut buffer).map_err(|_| LoadError::Sd)?;
        if n == 0 {
            break;
        }
        if data.len().saturating_add(n) > max {
            return Err(LoadError::WasmTooLarge);
        }
        data.extend_from_slice(&buffer[..n]);
    }
    Ok(data)
}
