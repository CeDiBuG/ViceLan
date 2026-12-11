//! `ViceLAN/settings.ini`, next to the `.asi`.
//!
//! The menu changes the settings while the game runs, and the file can be
//! edited by hand too, so it is re-read here rather than trusted once at
//! startup; a change bumps [`Live::version`] so a live session can drop and
//! redial with it.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::config::Config;

pub struct Live {
    settings: PathBuf,
    cfg: Mutex<Config>,
    text: Mutex<String>,
    version: AtomicU64,
}

impl Live {
    /// `settings` may be empty: then the file is never read or written and the
    /// settings stay what they were at startup.
    pub fn new(settings: PathBuf, cfg: Config) -> Live {
        Live {
            settings,
            cfg: Mutex::new(cfg),
            text: Mutex::new(String::new()),
            version: AtomicU64::new(0),
        }
    }

    /// The settings as last read.
    pub fn config(&self) -> Config {
        self.cfg.lock().map(|c| c.clone()).unwrap_or_default()
    }

    /// A number that changes whenever the file does.
    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Relaxed)
    }

    /// Re-reads the file. `true` when it said something new.
    pub fn reload(&self) -> bool {
        if self.settings.as_os_str().is_empty() {
            return false;
        }
        let Ok(text) = std::fs::read_to_string(&self.settings) else {
            return false;
        };
        {
            let Ok(mut last) = self.text.lock() else {
                return false;
            };
            if *last == text {
                return false;
            }
            *last = text.clone();
        }
        let cfg = Config::parse(&text);
        if let Ok(mut slot) = self.cfg.lock() {
            *slot = cfg;
        }
        self.version.fetch_add(1, Ordering::Relaxed);
        true
    }

    /// Writes the settings back: the menu's own edits (the session, a name).  This copy is kept in step and the version
    /// is left alone, so our own write is not mistaken for someone else's and
    /// does not drop the session by itself.
    pub fn save(&self, cfg: &Config) {
        if let Ok(mut slot) = self.cfg.lock() {
            *slot = cfg.clone();
        }
        if self.settings.as_os_str().is_empty() {
            return;
        }
        let text = cfg.to_text();
        if let Ok(mut last) = self.text.lock() {
            *last = text.clone();
        }
        let _ = std::fs::write(&self.settings, text);
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vicelan-live-{}-{name}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn a_changed_file_is_noticed_once() {
        let dir = temp("reload");
        let settings = dir.join("settings.ini");
        std::fs::write(&settings, "enabled=1\njoin_code=ABC234\n").unwrap();
        let live = Live::new(settings.clone(), Config::default());
        assert!(live.reload());
        assert_eq!(live.config().join_code, "ABC234");
        let version = live.version();
        assert!(!live.reload()); // the same text is not a change
        assert_eq!(live.version(), version);

        std::fs::write(&settings, "enabled=0\n").unwrap();
        assert!(live.reload());
        assert!(!live.config().enabled);
        assert_ne!(live.version(), version);
    }

    #[test]
    fn saving_is_not_someone_else_editing_the_file() {
        let dir = temp("save");
        let settings = dir.join("settings.ini");
        std::fs::write(&settings, "enabled=0\n").unwrap();
        let live = Live::new(settings.clone(), Config::default());
        assert!(live.reload());
        let version = live.version();

        let cfg = Config { enabled: true, name: "satanas".into(), ..live.config() };
        live.save(&cfg);
        assert!(!live.reload()); // our own write is already known
        assert_eq!(live.version(), version);
        assert_eq!(live.config().name, "satanas");
        let text = std::fs::read_to_string(&settings).unwrap();
        assert!(text.contains("\nname=satanas\n"));
        assert!(text.contains("\nenabled=1\n"));
        assert_eq!(Config::parse(&text), cfg);
    }

    #[test]
    fn no_file_is_no_change_and_no_write() {
        let live = Live::new(PathBuf::new(), Config::default());
        assert!(!live.reload());
        assert_eq!(live.version(), 0);
        live.save(&Config::default());
    }
}
