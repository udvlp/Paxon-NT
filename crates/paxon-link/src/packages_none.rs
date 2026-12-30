//! [`super::packages`] in a browser: a page is no package of the system.

use std::path::{Path, PathBuf};

/// (There is none.)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packages {
    pub window: PathBuf,
}

/// Why a new version was not installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    Cancelled,
    NoWay(String),
    Failed(String),
}

pub fn here() -> Option<Packages> {
    None
}

impl Packages {
    pub fn install(&self, _version: &str) -> Result<(), Failure> {
        Err(Failure::NoWay("a page".into()))
    }
}

pub fn renew_core(_settings: &Path) {}
