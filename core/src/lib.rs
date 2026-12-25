//! Keeps the game on this computer the same as the newest release.
//!
//! A release is three kinds of file: `game.json` (signed; which version is newest), one index per
//! platform (which files, and which chunks each is made of) and one blob with every chunk packed.
//! See Docs/How it works.md.
mod download;
mod files;
mod format;
mod install;

pub use format::{Chunk, FORMAT, GameFile, Index, PlatformRef, Release, Signed, hash, public_key};
pub use install::{Installed, Launcher, Progress, State, Step, own_programs};

/// The build this computer needs, as releases name it.
pub fn platform() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows-x86_64"
    } else if cfg!(target_os = "macos") {
        "macos-universal"
    } else {
        "linux-x86_64"
    }
}
