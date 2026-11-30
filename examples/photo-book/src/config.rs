use crate::photo_book::Range;
use crate::photo_book::Seconds;
use floating_board::CardShape;
use serde::Deserialize;
use serde::Serialize;
use smearor_commons_geometry::Factor;
use smearor_commons_geometry::Pixels;
use std::fs;
use std::io;
use std::path::Path;
use std::path::PathBuf;

/// Directory name under `glib::user_config_dir()` for saved configs.
const CONFIG_DIR_NAME: &str = "photo-book";
/// File extension of saved configs.
const CONFIG_EXTENSION: &str = "json";
/// The file holding the name of the profile loaded last - read back
/// on startup to restore the session's active config. Carries no
/// `.json` extension so `stored_names` never lists it.
const CURRENT_FILE_NAME: &str = "current";

/// Serializable photo-book configuration: the book's name, the photo
/// folder and background image, the population/lifetime/rest ranges,
/// the patrol speed and the spawnable shape set. Saved as JSON under
/// `~/.config/photo-book/` by the controls card.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PhotoBookConfig {
    /// The configuration name - also the file stem on save.
    pub name: String,
    /// The folder the photo pool is drawn from.
    pub image_folder: Option<PathBuf>,
    /// The background image of the board's content layer.
    pub background: Option<PathBuf>,
    /// The patrol speed multiplier - `1.0` is the base drift speed.
    pub speed: Factor,
    /// The tumble ramp duration range - how long a spin ramp on a
    /// patrol leg runs.
    pub tumble_seconds: Range<Seconds>,
    /// The collision kick boost range - the scatter impulse
    /// multiplier on a bump.
    pub kick_boost: Range<Factor>,
    /// The population bounds of live photo cards.
    pub photo_count: Range<usize>,
    /// The lifetime draw range.
    pub lifetime_seconds: Range<Seconds>,
    /// The rest delay draw range between a card's death and the
    /// gated respawn.
    pub rest_seconds: Range<Seconds>,
    /// The card size draw range - the spawned card's larger bounding
    /// box edge in pixels.
    pub card_size: Range<Pixels>,
    /// The shapes photo cards may spawn as.
    pub shapes: Vec<CardShape>,
}

impl Default for PhotoBookConfig {
    fn default() -> Self {
        Self {
            name: "default".to_string(),
            image_folder: None,
            background: None,
            speed: Factor::new(5.0),
            tumble_seconds: Range::new(Seconds::new(12.0), Seconds::new(15.0)),
            kick_boost: Range::new(Factor::new(8.0), Factor::new(10.0)),
            photo_count: Range::new(5, 10),
            lifetime_seconds: Range::new(Seconds::new(20.0), Seconds::new(40.0)),
            rest_seconds: Range::new(Seconds::new(10.0), Seconds::new(20.0)),
            card_size: Range::new(Pixels::new(240.0), Pixels::new(480.0)),
            shapes: vec![CardShape::Rectangle, CardShape::Circle, CardShape::Hexagon, CardShape::Octagon],
        }
    }
}

impl PhotoBookConfig {
    /// The directory stored configs live in (`~/.config/photo-book`).
    pub fn config_dir() -> PathBuf {
        gtk4::glib::user_config_dir().join(CONFIG_DIR_NAME)
    }

    /// The file `name` persists to.
    pub fn file_for(name: &str) -> PathBuf {
        Self::config_dir().join(format!("{}.{CONFIG_EXTENSION}", sanitize_name(name)))
    }

    /// The stored config names (file stems), sorted for a stable pick
    /// order in the load dropdown.
    pub fn stored_names() -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(Self::config_dir())
            .map(|entries| {
                entries
                    .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                    .filter(|path| path.extension().is_some_and(|extension| extension == CONFIG_EXTENSION))
                    .filter_map(|path| path.file_stem().map(|stem| stem.to_string_lossy().into_owned()))
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    /// Saves the config under its `name`; returns the written path.
    pub fn save(&self) -> io::Result<PathBuf> {
        fs::create_dir_all(Self::config_dir())?;
        let path = Self::file_for(&self.name);
        let json = serde_json::to_string_pretty(self).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        fs::write(&path, json)?;
        Ok(path)
    }

    /// Loads a config from `path`.
    pub fn load(path: &Path) -> io::Result<Self> {
        let json = fs::read_to_string(path)?;
        serde_json::from_str(&json).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
    }

    /// Remembers `name` as the active profile - written on every
    /// successful save and load so the next session restores it.
    pub fn save_current_name(name: &str) -> io::Result<()> {
        fs::create_dir_all(Self::config_dir())?;
        fs::write(Self::current_file(), name)
    }

    /// The profile restored on startup: the config named by the
    /// `current` file, `None` when there is none or it no longer
    /// parses.
    pub fn load_current() -> Option<Self> {
        let name = fs::read_to_string(Self::current_file()).ok()?;
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        Self::load(&Self::file_for(name)).ok()
    }

    /// The file [`Self::save_current_name`]/[`Self::load_current`]
    /// persist the active profile's name in.
    fn current_file() -> PathBuf {
        Self::config_dir().join(CURRENT_FILE_NAME)
    }
}

/// A file-stem-safe config name: ASCII alphanumerics, `-` and `_` pass
/// through, everything else folds to `_`; an empty result falls back
/// to `config`. `stored_names` returns these stems - compare profiles
/// by stem, not by display name.
pub fn sanitize_name(name: &str) -> String {
    let stem: String = name
        .trim()
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '_'
            }
        })
        .collect();
    if stem.is_empty() { "config".to_string() } else { stem }
}
