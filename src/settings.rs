use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowGeometry {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub privacy: bool,
    pub focus: bool,
    pub always_on_top: bool,
    pub capture_shield: bool,
    pub app_lock: bool,
    pub zoom_percent: u16,
    pub download_dir: Option<String>,
    pub download_ask_each_time: bool,
    pub download_organize_by_portal: bool,
    pub download_auto_open: bool,
    pub taskbar_flash: bool,
    pub window: Option<WindowGeometry>,
}

const MIN_RESTORE_SIZE: u32 = 200;
pub const MIN_ZOOM_PERCENT: u16 = 70;
pub const MAX_ZOOM_PERCENT: u16 = 150;
pub const DEFAULT_ZOOM_PERCENT: u16 = 100;

impl Default for Settings {
    fn default() -> Self {
        Self {
            privacy: false,
            focus: false,
            always_on_top: false,
            capture_shield: false,
            app_lock: false,
            zoom_percent: DEFAULT_ZOOM_PERCENT,
            download_dir: None,
            download_ask_each_time: false,
            download_organize_by_portal: true,
            download_auto_open: false,
            taskbar_flash: false,
            window: None,
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .map(|text| Self::parse(&text))
            .unwrap_or_default()
    }

    /// Writes through a temp file so a crash mid-write never leaves a truncated config.
    pub fn save(&self, path: &Path) {
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, self.serialize()).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        }
    }

    pub fn set_zoom_percent(&mut self, percent: u16) {
        self.zoom_percent = percent.clamp(MIN_ZOOM_PERCENT, MAX_ZOOM_PERCENT);
    }

    pub fn zoom_factor(&self) -> f64 {
        f64::from(self.zoom_percent) / 100.0
    }

    pub fn parse(text: &str) -> Self {
        let mut settings = Settings::default();
        let (mut x, mut y, mut w, mut h) = (None, None, None, None);
        let mut maximized = false;

        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "privacy" => settings.privacy = value == "1",
                "focus" => settings.focus = value == "1",
                "always_on_top" => settings.always_on_top = value == "1",
                "capture_shield" => settings.capture_shield = value == "1",
                "app_lock" => settings.app_lock = value == "1",
                "zoom_percent" => {
                    if let Ok(z) = value.parse::<u16>() {
                        settings.set_zoom_percent(z);
                    }
                }
                "download_dir" => {
                    settings.download_dir = if value.is_empty() {
                        None
                    } else {
                        Some(value.to_string())
                    };
                }
                "download_ask_each_time" => settings.download_ask_each_time = value == "1",
                "download_organize_by_portal" => settings.download_organize_by_portal = value == "1",
                "download_auto_open" => settings.download_auto_open = value == "1",
                "taskbar_flash" => settings.taskbar_flash = value == "1",
                "window.x" => x = value.parse::<i32>().ok(),
                "window.y" => y = value.parse::<i32>().ok(),
                "window.width" => w = value.parse::<u32>().ok(),
                "window.height" => h = value.parse::<u32>().ok(),
                "window.maximized" => maximized = value == "1",
                _ => {}
            }
        }

        if let (Some(x), Some(y), Some(width), Some(height)) = (x, y, w, h) {
            if width >= MIN_RESTORE_SIZE && height >= MIN_RESTORE_SIZE {
                settings.window = Some(WindowGeometry {
                    x,
                    y,
                    width,
                    height,
                    maximized,
                });
            }
        }

        settings
    }

    pub fn serialize(&self) -> String {
        let flag = |b: bool| if b { "1" } else { "0" };
        let clean_dir = self
            .download_dir
            .as_deref()
            .unwrap_or("")
            .replace(['\r', '\n'], "");
        let mut out = format!(
            "privacy={}\nfocus={}\nalways_on_top={}\ncapture_shield={}\napp_lock={}\nzoom_percent={}\ndownload_dir={}\ndownload_ask_each_time={}\ndownload_organize_by_portal={}\ndownload_auto_open={}\ntaskbar_flash={}\n",
            flag(self.privacy),
            flag(self.focus),
            flag(self.always_on_top),
            flag(self.capture_shield),
            flag(self.app_lock),
            self.zoom_percent,
            clean_dir,
            flag(self.download_ask_each_time),
            flag(self.download_organize_by_portal),
            flag(self.download_auto_open),
            flag(self.taskbar_flash),
        );
        if let Some(g) = self.window {
            out.push_str(&format!(
                "window.x={}\nwindow.y={}\nwindow.width={}\nwindow.height={}\nwindow.maximized={}\n",
                g.x,
                g.y,
                g.width,
                g.height,
                flag(g.maximized)
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_all_fields() {
        let original = Settings {
            privacy: true,
            focus: false,
            always_on_top: true,
            capture_shield: true,
            app_lock: true,
            zoom_percent: 115,
            download_dir: Some("D:\\Arsip\\WhatsApp".into()),
            download_ask_each_time: true,
            download_organize_by_portal: false,
            download_auto_open: true,
            taskbar_flash: true,
            window: Some(WindowGeometry {
                x: -8,
                y: 40,
                width: 1280,
                height: 800,
                maximized: true,
            }),
        };
        assert_eq!(Settings::parse(&original.serialize()), original);
    }

    #[test]
    fn clamps_zoom_and_ignores_tiny_windows() {
        let parsed = Settings::parse(
            "nonsense\nprivacy=1\nzoom_percent=300\nwindow.x=10\nwindow.y=10\nwindow.width=50\nwindow.height=50\n",
        );
        assert!(parsed.privacy);
        assert_eq!(parsed.zoom_percent, MAX_ZOOM_PERCENT);
        assert_eq!(parsed.window, None);
        assert!(!parsed.taskbar_flash);
        assert!(parsed.download_organize_by_portal);
    }

    #[test]
    fn empty_input_gives_defaults() {
        assert_eq!(Settings::parse(""), Settings::default());
    }
}
