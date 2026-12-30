//! The versions of WoW: their names, and what we put into their folders.

use crate::ADDON;
use gnomelink::folder;
use include_dir::{include_dir, Dir};
use std::borrow::Cow;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

static FILES: Dir = include_dir!("$CARGO_MANIFEST_DIR/../addon/GnomeDS");
/// GnomeLink puts this file into its data folder.
const NOTE: &str = "GnomeLink.txt";

/// What players call the version in this folder
pub fn name(game: &Path) -> String {
    let folder = game.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    if folder == "_xptr_" {
        return "PTR 2".into();
    }
    let words = folder.split('_').filter(|word| !word.is_empty()).map(|word| match word {
        "ptr" => "PTR".into(),
        _ => word[..1].to_uppercase() + &word[1..],
    });
    words.collect::<Vec<_>>().join(" ")
}

/// Test realms are off until the player wants them.
pub fn is_test(game: &Path) -> bool {
    let folder = game.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    folder.contains("ptr") || folder.contains("beta")
}

/// The folder through which app and addon talk
pub fn data(game: &Path) -> PathBuf {
    folder::addons(game).join(format!("{ADDON}_Data"))
}

/// Puts the addon into the game.
pub fn install(game: &Path) -> io::Result<()> {
    write(&FILES, &folder::addons(game).join(ADDON), folder::interface(game))
}

/// Removes what we have put there. Leaves everything alone that doesn't look like ours.
pub fn remove(game: &Path) -> io::Result<()> {
    for (folder, sign) in [(data(game), NOTE), (folder::addons(game).join(ADDON), "GnomeDS.toc")] {
        if folder.join(sign).is_file() && !is_link(&folder) {
            fs::remove_dir_all(folder)?;
        }
    }
    Ok(())
}

fn is_link(folder: &Path) -> bool {
    fs::symlink_metadata(folder).is_ok_and(|data| data.file_type().is_symlink())
}

/// After a patch WoW turns off addons that don't name its new number, so the installed one is always added.
fn toc(text: &str, interface: Option<u32>) -> String {
    let start = "## Interface: ";
    text.lines().map(|line| match (line.strip_prefix(start), interface) {
        (Some(numbers), Some(own)) if !numbers.split(", ").any(|number| number == own.to_string()) => format!("{start}{numbers}, {own}\n"),
        _ => format!("{line}\n"),
    }).collect()
}

/// Only writes what is different. A link to a folder of a developer stays as it is.
fn write(files: &Dir, target: &Path, interface: Option<u32>) -> io::Result<()> {
    if is_link(target) {
        return Ok(());
    }
    fs::create_dir_all(target)?;
    for file in files.files() {
        let place = target.join(file.path().file_name().expect("a name"));
        let content = match file.contents_utf8() {
            Some(text) if place.extension().is_some_and(|end| end == "toc") => Cow::Owned(toc(text, interface).into_bytes()),
            _ => Cow::Borrowed(file.contents()),
        };
        if fs::read(&place).ok().as_deref() != Some(&content) {
            fs::write(place, content)?;
        }
    }
    files.dirs().try_for_each(|dir| write(dir, &target.join(dir.path().file_name().expect("a name")), interface))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        let all = ["_retail_", "_forever_", "_classic_", "_classic_era_", "_anniversary_", "_ptr_", "_xptr_", "_classic_era_ptr_", "_classic_beta_"];
        let names = ["Retail", "Forever", "Classic", "Classic Era", "Anniversary", "PTR", "PTR 2", "Classic Era PTR", "Classic Beta"];
        assert_eq!(all.map(|folder| name(Path::new(folder))), names);
        assert_eq!(all.map(|folder| is_test(Path::new(folder))), [false, false, false, false, false, true, true, true, true]);
    }

    #[test]
    fn a_patch_does_not_turn_the_addon_off() {
        let text = "## Interface: 120107, 16001\n## Title: X\n";
        assert_eq!(toc(text, Some(16001)), text);
        assert_eq!(toc(text, None), text);
        assert_eq!(toc(text, Some(120205)), "## Interface: 120107, 16001, 120205\n## Title: X\n");
    }

    #[test]
    fn it_only_removes_its_own() {
        let home = tempfile::tempdir().unwrap();
        install(home.path()).unwrap();
        assert!(folder::addons(home.path()).join("GnomeDS/Art/Case.blp").is_file());
        fs::create_dir_all(data(home.path())).unwrap();
        remove(home.path()).unwrap();
        assert!(!folder::addons(home.path()).join(ADDON).exists());
        assert!(data(home.path()).exists(), "without the note it isn't ours");
        fs::write(data(home.path()).join(NOTE), "").unwrap();
        remove(home.path()).unwrap();
        assert!(!data(home.path()).exists());
        remove(home.path()).unwrap(); // nothing left, no problem
    }
}
