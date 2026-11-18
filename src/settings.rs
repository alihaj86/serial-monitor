use crate::filter::{Filter, Mode};
use serde::{Deserialize, Serialize};
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub port: String,
    pub baud: u32,
    pub bits: u8,
    pub parity: usize,
    pub stops: u8,
    pub flow: usize,
    pub filters: Vec<Filter>,
    pub dark: bool,
    pub font: f32,
    pub limit: usize,
    pub timestamps: bool,
    pub reconnect: bool,
    pub filters_visible: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            port: String::new(),
            baud: 115200,
            bits: 8,
            parity: 0,
            stops: 1,
            flow: 0,
            filters: [
                ("ERROR", [255, 90, 90]),
                ("WARN", [255, 200, 70]),
                ("INFO", [100, 210, 140]),
            ]
            .into_iter()
            .map(|(p, c)| Filter {
                pattern: p.into(),
                color: c,
                mode: Mode::Highlight,
                ..Filter::default()
            })
            .collect(),
            dark: true,
            font: 14.0,
            limit: 50000,
            timestamps: true,
            reconnect: false,
            filters_visible: false,
        }
    }
}
fn path() -> Result<std::path::PathBuf, String> {
    directories::ProjectDirs::from("org", "SerialMonitor", "SerialMonitor")
        .map(|d| d.config_dir().join("settings.json"))
        .ok_or_else(|| "Cannot locate settings directory".into())
}
pub fn load() -> Result<Settings, String> {
    let p = path()?;
    if !p.exists() {
        return Ok(Settings::default());
    }
    serde_json::from_slice(&std::fs::read(p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}
pub fn save(s: &Settings) -> Result<(), String> {
    let p = path()?;
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let temporary = p.with_extension("json.tmp");
    std::fs::write(
        &temporary,
        serde_json::to_vec_pretty(s).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    std::fs::rename(temporary, p).map_err(|e| e.to_string())
}
