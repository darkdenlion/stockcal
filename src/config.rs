use crate::model::{ThemeName, WatchlistFile};
use clap::Parser;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "stockcal", about = "Terminal Stock Earnings & Events Calendar")]
pub struct CliArgs {
    /// Ticker symbols to track
    pub tickers: Vec<String>,

    /// Color theme: dark, light, solarized, gruvbox
    #[arg(short, long)]
    pub theme: Option<String>,

    /// Refresh interval in seconds
    #[arg(long)]
    pub refresh: Option<u64>,

    /// Path to config file
    #[arg(short, long)]
    pub config: Option<PathBuf>,
}

#[derive(Debug, Deserialize, Serialize, Default)]
pub struct ConfigFile {
    #[serde(default)]
    pub watchlist: Vec<String>,
    #[serde(default = "default_refresh")]
    pub refresh_interval: u64,
    pub theme: Option<String>,
}

fn default_refresh() -> u64 {
    300
}

pub fn config_dir() -> PathBuf {
    let dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("stockcal");
    std::fs::create_dir_all(&dir).ok();
    dir
}

pub fn load_config(path: Option<&PathBuf>) -> ConfigFile {
    let config_path = path.cloned().unwrap_or_else(|| config_dir().join("config.toml"));
    match std::fs::read_to_string(&config_path) {
        Ok(content) => toml::from_str(&content).unwrap_or_default(),
        Err(_) => ConfigFile::default(),
    }
}

pub fn load_watchlist() -> WatchlistFile {
    let path = config_dir().join("watchlist.toml");
    match std::fs::read_to_string(&path) {
        Ok(content) => toml::from_str(&content).unwrap_or_default(),
        Err(_) => WatchlistFile::default(),
    }
}

pub fn save_watchlist(wl: &WatchlistFile) {
    let path = config_dir().join("watchlist.toml");
    if let Ok(content) = toml::to_string(wl) {
        std::fs::write(&path, content).ok();
    }
}

pub struct ResolvedConfig {
    pub watchlist: Vec<String>,
    pub refresh_interval: u64,
    pub theme: ThemeName,
}

pub fn resolve(args: &CliArgs, config: &ConfigFile) -> ResolvedConfig {
    let watchlist = if !args.tickers.is_empty() {
        args.tickers.iter().map(|s| s.to_uppercase()).collect()
    } else if !config.watchlist.is_empty() {
        config.watchlist.iter().map(|s| s.to_uppercase()).collect()
    } else {
        let saved = load_watchlist();
        saved.symbols
    };

    let refresh_interval = args.refresh.unwrap_or(config.refresh_interval);

    let theme = args
        .theme
        .as_deref()
        .or(config.theme.as_deref())
        .map(ThemeName::from_str)
        .unwrap_or(ThemeName::Dark);

    ResolvedConfig {
        watchlist,
        refresh_interval,
        theme,
    }
}
