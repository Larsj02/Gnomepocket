//! Everything the app does, without its window.

pub mod app;
pub mod emulator;
pub mod icons;
pub mod library;
pub mod notice;
pub mod picture;
pub mod settings;
pub mod updates;
pub mod wow;

pub use gnomelink::folder;
pub use pocket_emulator::consoles::Console;

/// The public name. In the addon it is in Core.lua.
pub const NAME: &str = "Gnome Pocket";
/// The same for files and folders
pub const FILE_NAME: &str = "Gnomepocket";
/// Folder of the addon in the game, and its four letters. The same as in the addon.
pub const ADDON: &str = "GnomeDS";
pub const ID: &str = "GDS1";
pub const PROTOCOL: u8 = 2;
/// Dots between the two screens, hidden behind the hinge. The same as in the addon.
pub const HINGE: usize = 64;
