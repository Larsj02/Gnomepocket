//! Keeps the app up to date. Only installers with our signature count, see `gnomelink::update`.

use gnomelink::update::{newer, start_installer, Update};
use std::path::Path;

const SERVER: &str = "https://gnomepocket.functions.hybridlogic.tech";
/// The public key. The other half never leaves the PC of the maker, see tools/release.py.
const KEY: &str = include_str!("../release.pub");
const ASSET: &str = "app";

type Install = Box<dyn Fn(&[u8], bool) -> Result<(), String> + Send + Sync>;

pub struct Updates {
    source: Update,
    version: String,
    install: Install,
}

impl Updates {
    /// `version` is the one of the running app, `cache` a folder for the installer.
    pub fn new(version: &str, cache: &Path) -> Updates {
        let cache = cache.to_path_buf();
        Updates::with(SERVER, KEY.trim(), version, Box::new(move |data, hidden| start_installer(data, &cache, "Gnomepocket", hidden)))
    }

    pub fn with(server: &str, key: &str, version: &str, install: Install) -> Updates {
        Updates { source: Update::new(server, key), version: version.into(), install }
    }

    /// A version that is newer than ours
    pub fn look(&self) -> Result<Option<String>, String> {
        let latest = self.source.latest()?;
        let version = latest[ASSET]["version"].as_str().unwrap_or_default();
        Ok(newer(version, Some(&self.version)).then(|| version.into()))
    }

    /// The installer ends the app and starts the new one. `hidden`: without a window
    pub fn install(&self, version: &str, hidden: bool) -> Result<(), String> {
        (self.install)(&self.source.download(ASSET, version)?, hidden)
    }
}
