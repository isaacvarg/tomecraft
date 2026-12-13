//! Which version of Tomecraft is running, whether a newer one is out, and how
//! to update it, by how it was installed.
//!
//! Releases come from GitHub (`REPO`). An AppImage can replace itself with the
//! new one ([`install_appimage`]); other installs get the steps to run.

mod appimage;
mod install;
mod release;

use std::fmt;

pub use appimage::{install_appimage, relaunch_command};
pub use install::{Install, NixVia, Places, Program, Steps, detect, steps};
pub use release::{Asset, Check, Release, check, is_newer, latest};

/// The version of this build, from the workspace `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The GitHub repository releases are published to.
pub const REPO: &str = "isaacvarg/tomecraft";

/// Where people find Tomecraft and its releases.
pub const HOMEPAGE: &str = "https://github.com/isaacvarg/tomecraft";
pub const RELEASES_PAGE: &str = "https://github.com/isaacvarg/tomecraft/releases";

/// Something went wrong while checking for or installing an update. The
/// message is written for people, not for matching on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(String);

impl Error {
    pub(crate) fn new(msg: impl Into<String>) -> Self {
        Self(msg.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self(e.to_string())
    }
}
