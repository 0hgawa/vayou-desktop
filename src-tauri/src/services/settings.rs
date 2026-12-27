use serde::{Deserialize, Serialize};
use tracing::info;

use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerSettings {
    pub volume: f64,
    pub speed: f64,
    pub remember_position: bool,
    pub auto_play: bool,
    #[serde(default = "default_lang")]
    pub language: String,
    #[serde(default)]
    pub recent_files: Vec<RecentFile>,
    #[serde(default)]
    pub subtitle_style: SubtitleStyleSettings,
    #[serde(default = "default_translate_lang")]
    pub translate_lang: String,
    #[serde(default)]
    pub preferred_audio_lang: String,
    #[serde(default)]
    pub preferred_subtitle_lang: String,
    #[serde(default)]
    pub volume_boost: bool,
    #[serde(default = "default_true")]
    pub apply_embedded_styles: bool,
    #[serde(default = "default_true")]
    pub remember_selections: bool,
    #[serde(default)]
    pub subtitle_encoding: String,
    #[serde(default)]
    pub equalizer_enabled: bool,
    #[serde(default)]
    pub keybindings: std::collections::HashMap<String, String>,
    #[serde(default = "default_wheel_action")]
    pub wheel_action: String,
    #[serde(default = "default_wheel_frame_jump")]
    pub wheel_frame_jump: u32,
}

const fn default_true() -> bool { true }

fn default_translate_lang() -> String { "off".into() }

fn default_wheel_action() -> String { "volume".into() }

const fn default_wheel_frame_jump() -> u32 { 1 }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubtitleStyleSettings {
    pub font: String,
    pub size: u32,
    pub color: String,
    pub border_color: String,
    pub border_size: u32,
    pub position: u32,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub shadow: u32,
}

fn default_lang() -> String { "en".into() }

impl Default for SubtitleStyleSettings {
    fn default() -> Self {
        Self {
            font: "Segoe UI".into(),
            // mpv's own default — the only documented recommendation for this
            // number. The 55 this carried was 45% above it with nothing behind it.
            size: 38,
            color: "#ffffff".into(),
            border_color: "#000000".into(),
            border_size: 3,
            position: 100,
            bold: false,
            shadow: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentFile {
    pub path: String,
    pub title: String,
    pub position: f64,
    pub timestamp: i64,
    #[serde(default)]
    pub audio_track: Option<i64>,
    #[serde(default)]
    pub sub_track: Option<i64>,
}

impl Default for PlayerSettings {
    fn default() -> Self {
        Self {
            volume: 100.0,
            speed: 1.0,
            remember_position: true,
            auto_play: true,
            language: "en".into(),
            recent_files: Vec::new(),
            subtitle_style: SubtitleStyleSettings::default(),
            translate_lang: default_translate_lang(),
            preferred_audio_lang: String::new(),
            preferred_subtitle_lang: String::new(),
            volume_boost: false,
            apply_embedded_styles: true,
            remember_selections: true,
            subtitle_encoding: String::new(),
            equalizer_enabled: false,
            keybindings: std::collections::HashMap::new(),
            wheel_action: default_wheel_action(),
            wheel_frame_jump: default_wheel_frame_jump(),
        }
    }
}

impl PlayerSettings {
    fn config_path() -> std::path::PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .join("Vayou")
            .join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        match std::fs::read_to_string(&path) {
            Ok(data) => serde_json::from_str(&data).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<(), AppError> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| AppError::Config(e.to_string()))?;
        std::fs::write(&path, json)?;
        info!("Settings saved to {}", path.display());
        Ok(())
    }

    pub fn touch_recent(&mut self, path: &str, title: &str, position: f64) {
        // Preserve track selections when updating other fields.
        let (audio, sub) = self.recent_files.iter()
            .find(|f| f.path == path)
            .map_or((None, None), |f| (f.audio_track, f.sub_track));
        self.recent_files.retain(|f| f.path != path);
        self.recent_files.insert(0, RecentFile {
            path: path.to_string(),
            title: title.to_string(),
            position,
            timestamp: chrono::Utc::now().timestamp(),
            audio_track: audio,
            sub_track: sub,
        });
        self.recent_files.truncate(20);
    }

    pub fn set_audio_track(&mut self, path: &str, id: Option<i64>) {
        if let Some(f) = self.recent_files.iter_mut().find(|f| f.path == path) {
            f.audio_track = id;
        }
    }

    pub fn set_sub_track(&mut self, path: &str, id: Option<i64>) {
        if let Some(f) = self.recent_files.iter_mut().find(|f| f.path == path) {
            f.sub_track = id;
        }
    }

    pub fn get_saved_tracks(&self, path: &str) -> (Option<i64>, Option<i64>) {
        self.recent_files.iter()
            .find(|f| f.path == path)
            .map_or((None, None), |f| (f.audio_track, f.sub_track))
    }

    pub fn get_saved_position(&self, path: &str) -> Option<f64> {
        self.recent_files
            .iter()
            .find(|f| f.path == path)
            .map(|f| f.position)
            .filter(|&p| p > 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::PlayerSettings;

    #[test]
    #[allow(clippy::float_cmp)] // exact stored-then-read value, no arithmetic
    fn touch_recent_dedups_and_moves_to_front() {
        let mut s = PlayerSettings::default();
        s.touch_recent("a", "A", 10.0);
        s.touch_recent("b", "B", 20.0);
        s.touch_recent("a", "A", 30.0); // re-open "a"
        assert_eq!(s.recent_files.len(), 2);
        assert_eq!(s.recent_files[0].path, "a");
        assert_eq!(s.recent_files[0].position, 30.0);
    }

    #[test]
    fn recent_files_are_capped_at_twenty() {
        let mut s = PlayerSettings::default();
        for i in 0..25 {
            s.touch_recent(&format!("file{i}"), "", f64::from(i));
        }
        assert_eq!(s.recent_files.len(), 20);
        // The most recently touched file is at the front.
        assert_eq!(s.recent_files[0].path, "file24");
    }

    #[test]
    fn touch_recent_preserves_track_selections() {
        let mut s = PlayerSettings::default();
        s.touch_recent("a", "A", 5.0);
        s.set_audio_track("a", Some(2));
        s.set_sub_track("a", Some(3));
        // Re-touching the same file must not drop the saved tracks.
        s.touch_recent("a", "A", 9.0);
        assert_eq!(s.get_saved_tracks("a"), (Some(2), Some(3)));
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact stored-then-read value, no arithmetic
    fn saved_position_is_ignored_below_the_threshold() {
        let mut s = PlayerSettings::default();
        s.touch_recent("a", "", 0.5); // below the 1.0s resume threshold
        assert_eq!(s.get_saved_position("a"), None);
        s.touch_recent("a", "", 42.0);
        assert_eq!(s.get_saved_position("a"), Some(42.0));
        // An unknown file has no saved position.
        assert_eq!(s.get_saved_position("missing"), None);
    }

    #[test]
    fn missing_wheel_fields_keep_the_volume_default() {
        let s: PlayerSettings = serde_json::from_str(
            r#"{"volume":100.0,"speed":1.0,"remember_position":true,"auto_play":true}"#,
        )
        .unwrap();
        assert_eq!(s.wheel_action, "volume");
        assert_eq!(s.wheel_frame_jump, 1);
    }
}
