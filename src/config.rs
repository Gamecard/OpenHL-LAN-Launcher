use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const DEFAULT_PORT: u16 = 5000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quality {
    Low,
    Medium,
    High,
    Ultra,
}

impl Quality {
    pub const ALL: [Quality; 4] = [Quality::Low, Quality::Medium, Quality::High, Quality::Ultra];

    pub fn cli_value(self) -> &'static str {
        match self {
            Quality::Low => "low",
            Quality::Medium => "medium",
            Quality::High => "high",
            Quality::Ultra => "ultra",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Quality::Low => "Niedrig (low)",
            Quality::Medium => "Mittel (medium)",
            Quality::High => "Hoch (high)",
            Quality::Ultra => "Ultra (ultra)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VoiceMode {
    Ptt,
    Vad,
    Off,
}

impl VoiceMode {
    pub const ALL: [VoiceMode; 3] = [VoiceMode::Ptt, VoiceMode::Vad, VoiceMode::Off];

    pub fn cli_value(self) -> &'static str {
        match self {
            VoiceMode::Ptt => "ptt",
            VoiceMode::Vad => "vad",
            VoiceMode::Off => "off",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            VoiceMode::Ptt => "Push-to-Talk (Taste V)",
            VoiceMode::Vad => "Sprachaktivierung",
            VoiceMode::Off => "Aus",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub player_name: String,
    pub server_addr: String,
    pub quality: Quality,
    pub voice_mode: VoiceMode,
    pub server_name: String,
    pub server_bind_ip: String,
    pub server_port: u16,
    pub client_exe: String,
    pub server_exe: String,
    pub game_dir: String,
    pub openhl_home: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        let lan_ip = detect_lan_ip()
            .map(|ip| ip.to_string())
            .unwrap_or_else(|| "127.0.0.1".to_owned());

        let mut cfg = Self {
            player_name: default_player_name(),
            server_addr: format!("{lan_ip}:{DEFAULT_PORT}"),
            quality: Quality::High,
            voice_mode: VoiceMode::Ptt,
            server_name: "Hogwarts LAN".to_owned(),
            server_bind_ip: lan_ip,
            server_port: DEFAULT_PORT,
            client_exe: String::new(),
            server_exe: String::new(),
            game_dir: String::new(),
            openhl_home: String::new(),
        };
        cfg.auto_detect_missing();
        cfg
    }
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        if let Some(portable) = portable_data_dir() {
            return portable.join("lan-gui-config.json");
        }
        if let Some(dir) = dirs::data_local_dir() {
            return dir.join("OpenHL").join("lan-gui-config.json");
        }
        PathBuf::from("lan-gui-config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        let mut cfg = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<AppConfig>(&raw).ok())
            .unwrap_or_default();
        cfg.auto_detect_missing();
        cfg
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Ordner erstellen fehlgeschlagen: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Serialisierung fehlgeschlagen: {e}"))?;
        std::fs::write(&path, json)
            .map_err(|e| format!("Speichern fehlgeschlagen ({}): {e}", path.display()))
    }

    pub fn auto_detect_all(&mut self) {
        self.client_exe.clear();
        self.server_exe.clear();
        self.game_dir.clear();
        self.openhl_home.clear();
        if let Some(ip) = detect_lan_ip() {
            self.server_bind_ip = ip.to_string();
        }
        self.auto_detect_missing();
    }

    pub fn auto_detect_missing(&mut self) {
        if self.client_exe.trim().is_empty() || !Path::new(&self.client_exe).is_file() {
            if let Some(p) = find_binary(if cfg!(windows) { "openhl.exe" } else { "openhl" }) {
                self.client_exe = p.to_string_lossy().into_owned();
            }
        }
        if self.server_exe.trim().is_empty() || !Path::new(&self.server_exe).is_file() {
            if let Some(p) = find_binary(if cfg!(windows) {
                "openhl-server.exe"
            } else {
                "openhl-server"
            }) {
                self.server_exe = p.to_string_lossy().into_owned();
            }
        }
        if self.game_dir.trim().is_empty() || !Path::new(&self.game_dir).is_dir() {
            if let Some(p) = find_hogwarts_legacy() {
                self.game_dir = p.to_string_lossy().into_owned();
            }
        }
        if self.openhl_home.trim().is_empty() {
            if let Some(portable) = portable_data_dir() {
                self.openhl_home = portable.to_string_lossy().into_owned();
            }
        }
        if self.server_bind_ip.trim().is_empty() {
            self.server_bind_ip = detect_lan_ip()
                .map(|ip| ip.to_string())
                .unwrap_or_else(|| "127.0.0.1".to_owned());
        }
    }
}

/// Erkennt einen lokalen `data/`-Ordner neben der Binary (oder in `~/OpenHL/data`).
fn portable_data_dir() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let beside = dir.join("data");
            if beside.is_dir() {
                return Some(beside);
            }
        }
    }
    #[cfg(not(windows))]
    if let Some(home) = dirs::home_dir() {
        let d = home.join("OpenHL").join("data");
        if d.is_dir() {
            return Some(d);
        }
    }
    None
}

fn default_player_name() -> String {
    if let Some(portable) = portable_data_dir() {
        let name_file = portable.join("player-name.txt");
        if let Ok(s) = std::fs::read_to_string(name_file) {
            let trimmed = s.lines().next().unwrap_or("").trim();
            if validate_player_name(trimmed).is_ok() {
                return trimmed.to_owned();
            }
        }
    }
    "Wizard".to_owned()
}

pub fn detect_lan_ip() -> Option<IpAddr> {
    let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    sock.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    sock.local_addr()
        .ok()
        .map(|a| a.ip())
        .filter(|ip| !ip.is_unspecified() && !ip.is_loopback())
}

fn find_binary(filename: &str) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(filename));
            candidates.push(dir.join("bin").join(filename));
            if let Some(parent) = dir.parent() {
                candidates.push(parent.join(filename));
                candidates.push(parent.join("bin").join(filename));
            }
        }
    }

    #[cfg(not(windows))]
    if let Some(home) = dirs::home_dir() {
        candidates.push(home.join("OpenHL").join("bin").join(filename));
        candidates.push(home.join("OpenHL").join(filename));
    }

    #[cfg(windows)]
    {
        if let Some(local) = dirs::data_local_dir() {
            candidates.push(local.join("Programs").join("OpenHL").join(filename));
            candidates.push(
                local
                    .join("Programs")
                    .join("OpenHL")
                    .join("server")
                    .join(filename),
            );
        }
        if let Some(home) = dirs::home_dir() {
            candidates.push(home.join("Desktop").join("OpenHL").join(filename));
            candidates.push(home.join("Downloads").join("OpenHL").join(filename));
        }
        candidates.push(PathBuf::from(r"C:\OpenHL").join(filename));
    }

    candidates.into_iter().find(|p| p.is_file())
}

fn find_hogwarts_legacy() -> Option<PathBuf> {
    let mut candidates = Vec::new();

    #[cfg(not(windows))]
    if let Some(home) = dirs::home_dir() {
        candidates.push(home.join(".local/share/Steam/steamapps/common/Hogwarts Legacy"));
        candidates.push(home.join(".steam/steam/steamapps/common/Hogwarts Legacy"));
        candidates.push(
            home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps/common/Hogwarts Legacy"),
        );
    }

    #[cfg(windows)]
    {
        for drive in ['C', 'D', 'E', 'F', 'G'] {
            candidates.push(PathBuf::from(format!(
                r"{drive}:\Program Files (x86)\Steam\steamapps\common\Hogwarts Legacy"
            )));
            candidates.push(PathBuf::from(format!(
                r"{drive}:\SteamLibrary\steamapps\common\Hogwarts Legacy"
            )));
            candidates.push(PathBuf::from(format!(
                r"{drive}:\Steam\steamapps\common\Hogwarts Legacy"
            )));
            candidates.push(PathBuf::from(format!(
                r"{drive}:\Program Files\Epic Games\HogwartsLegacy"
            )));
            candidates.push(PathBuf::from(format!(r"{drive}:\Games\Hogwarts Legacy")));
        }
    }

    candidates
        .into_iter()
        .find(|p| p.join("Phoenix").is_dir() || p.join("HogwartsLegacy.exe").is_file())
}

/// Exakte Namensregeln aus OpenHL (`shared::account::valid_character_name`).
pub fn validate_player_name(name: &str) -> Result<String, String> {
    let n = name.trim();
    let len = n.chars().count();
    if !(2..=24).contains(&len) {
        return Err("Name muss zwischen 2 und 24 Zeichen lang sein.".into());
    }
    if !n
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '\'' | '-' | '_'))
        || n.contains("  ")
    {
        return Err("Nur Buchstaben, Zahlen, Leerzeichen, ', - und _ erlaubt.".into());
    }
    let lower = n.to_ascii_lowercase();
    let reserved = [
        "con", "prn", "aux", "nul", "com0", "com1", "com2", "com3", "com4", "com5", "com6",
        "com7", "com8", "com9", "lpt0", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7",
        "lpt8", "lpt9",
    ];
    if reserved.contains(&lower.as_str()) {
        return Err("Dieser Name ist reserviert.".into());
    }
    Ok(n.to_owned())
}
