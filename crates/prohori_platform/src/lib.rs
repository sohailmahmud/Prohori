//! Platform conventions for locating per-user application data.
//!
//! Resolution is a pure function of an [`Environment`] (target OS + variables),
//! so detectors can be tested for every OS on any host. Path resolution never
//! touches the filesystem; [`process`] reads the OS process list (read-only).

pub mod process;

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TargetOs {
    Linux,
    MacOs,
    Windows,
}

impl TargetOs {
    pub const fn current() -> Option<Self> {
        if cfg!(target_os = "linux") {
            Some(TargetOs::Linux)
        } else if cfg!(target_os = "macos") {
            Some(TargetOs::MacOs)
        } else if cfg!(target_os = "windows") {
            Some(TargetOs::Windows)
        } else {
            None
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            TargetOs::Linux => "linux",
            TargetOs::MacOs => "macos",
            TargetOs::Windows => "windows",
        }
    }
}

/// Target OS plus the environment variables relevant to path resolution.
#[derive(Clone, Debug)]
pub struct Environment {
    pub os: TargetOs,
    vars: HashMap<String, OsString>,
}

/// Variables read from the process environment. Anything else is ignored.
pub const RELEVANT_VARS: &[&str] = &[
    "HOME",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "XDG_CACHE_HOME",
    "XDG_STATE_HOME",
    "CLAUDE_CONFIG_DIR",
    "CODEX_HOME",
    "CODEX_SQLITE_HOME",
    "PUB_CACHE",
    "GRADLE_USER_HOME",
    "ANDROID_HOME",
    "ANDROID_USER_HOME",
    "ANDROID_AVD_HOME",
    "OLLAMA_MODELS",
    "PNPM_HOME",
];

impl Environment {
    pub fn new(os: TargetOs) -> Self {
        Self {
            os,
            vars: HashMap::new(),
        }
    }

    pub fn with_var(mut self, name: &str, value: impl Into<OsString>) -> Self {
        self.vars.insert(name.to_owned(), value.into());
        self
    }

    /// The running process's environment, or `None` on an unsupported OS.
    pub fn current() -> Option<Self> {
        let os = TargetOs::current()?;
        let mut env = Self::new(os);
        for name in RELEVANT_VARS {
            if let Some(v) = std::env::var_os(name) {
                env.vars.insert((*name).to_owned(), v);
            }
        }
        Some(env)
    }

    /// A variable interpreted as a path. Empty or relative values are ignored
    /// (XDG Base Directory spec: relative paths are invalid).
    pub fn path_var(&self, name: &str) -> Option<PathBuf> {
        let v = self.vars.get(name)?;
        if v.is_empty() {
            return None;
        }
        let p = PathBuf::from(v);
        is_absolute_for(self.os, &p).then_some(p)
    }
}

/// `Path::is_absolute` depends on the host; this checks for the *target* OS so
/// Windows paths can be validated in tests on Linux and vice versa.
fn is_absolute_for(os: TargetOs, p: &std::path::Path) -> bool {
    let s = p.to_string_lossy();
    match os {
        TargetOs::Windows => {
            let b = s.as_bytes();
            (b.len() >= 3
                && b[0].is_ascii_alphabetic()
                && b[1] == b':'
                && (b[2] == b'\\' || b[2] == b'/'))
                || s.starts_with(r"\\")
        }
        _ => s.starts_with('/'),
    }
}

/// Standard per-user directories. `None` means the location could not be
/// determined (e.g. no home directory variable); callers must not guess.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownDirs {
    pub os: TargetOs,
    pub home: Option<PathBuf>,
    /// Linux `$XDG_CONFIG_HOME` or `~/.config`; macOS `~/Library/Application Support`;
    /// Windows `%APPDATA%` (roaming).
    pub config: Option<PathBuf>,
    /// Linux `$XDG_DATA_HOME` or `~/.local/share`; macOS `~/Library/Application Support`;
    /// Windows `%LOCALAPPDATA%`.
    pub data: Option<PathBuf>,
    /// Linux `$XDG_CACHE_HOME` or `~/.cache`; macOS `~/Library/Caches`;
    /// Windows `%LOCALAPPDATA%`.
    pub cache: Option<PathBuf>,
}

impl KnownDirs {
    pub fn resolve(env: &Environment) -> Self {
        let home = match env.os {
            TargetOs::Windows => env.path_var("USERPROFILE"),
            _ => env.path_var("HOME"),
        };
        let h = |rel: &str| home.as_ref().map(|h| h.join(rel));
        let (config, data, cache) = match env.os {
            TargetOs::Linux => (
                env.path_var("XDG_CONFIG_HOME").or_else(|| h(".config")),
                env.path_var("XDG_DATA_HOME").or_else(|| h(".local/share")),
                env.path_var("XDG_CACHE_HOME").or_else(|| h(".cache")),
            ),
            TargetOs::MacOs => (
                h("Library/Application Support"),
                h("Library/Application Support"),
                h("Library/Caches"),
            ),
            TargetOs::Windows => (
                env.path_var("APPDATA"),
                env.path_var("LOCALAPPDATA"),
                env.path_var("LOCALAPPDATA"),
            ),
        };
        Self {
            os: env.os,
            home,
            config,
            data,
            cache,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_defaults_and_xdg_overrides() {
        let env = Environment::new(TargetOs::Linux).with_var("HOME", "/home/u");
        let d = KnownDirs::resolve(&env);
        assert_eq!(d.home, Some("/home/u".into()));
        assert_eq!(d.config, Some("/home/u/.config".into()));
        assert_eq!(d.data, Some("/home/u/.local/share".into()));
        assert_eq!(d.cache, Some("/home/u/.cache".into()));

        let env = env
            .with_var("XDG_CONFIG_HOME", "/cfg")
            .with_var("XDG_CACHE_HOME", "relative/ignored");
        let d = KnownDirs::resolve(&env);
        assert_eq!(d.config, Some("/cfg".into()));
        assert_eq!(
            d.cache,
            Some("/home/u/.cache".into()),
            "relative XDG value ignored"
        );
    }

    #[test]
    fn macos_uses_library() {
        let env = Environment::new(TargetOs::MacOs).with_var("HOME", "/Users/u");
        let d = KnownDirs::resolve(&env);
        assert_eq!(
            d.config,
            Some("/Users/u/Library/Application Support".into())
        );
        assert_eq!(d.cache, Some("/Users/u/Library/Caches".into()));
    }

    #[test]
    fn windows_uses_profile_and_appdata() {
        let env = Environment::new(TargetOs::Windows)
            .with_var("USERPROFILE", r"C:\Users\u")
            .with_var("APPDATA", r"C:\Users\u\AppData\Roaming")
            .with_var("LOCALAPPDATA", r"C:\Users\u\AppData\Local")
            .with_var("HOME", "/ignored/on/windows");
        let d = KnownDirs::resolve(&env);
        assert_eq!(d.home, Some(r"C:\Users\u".into()));
        assert_eq!(d.config, Some(r"C:\Users\u\AppData\Roaming".into()));
        assert_eq!(d.data, Some(r"C:\Users\u\AppData\Local".into()));
    }

    #[test]
    fn missing_or_empty_home_is_unknown_not_guessed() {
        let d = KnownDirs::resolve(&Environment::new(TargetOs::Linux).with_var("HOME", ""));
        assert_eq!(d.home, None);
        assert_eq!(d.config, None);
        let d = KnownDirs::resolve(&Environment::new(TargetOs::Windows));
        assert_eq!(d.home, None);
        assert_eq!(d.config, None);
    }

    #[test]
    fn windows_absolute_detection() {
        assert!(is_absolute_for(
            TargetOs::Windows,
            std::path::Path::new(r"D:\x")
        ));
        assert!(is_absolute_for(
            TargetOs::Windows,
            std::path::Path::new(r"\\server\share")
        ));
        assert!(!is_absolute_for(
            TargetOs::Windows,
            std::path::Path::new("/x")
        ));
        assert!(!is_absolute_for(
            TargetOs::Linux,
            std::path::Path::new("x/y")
        ));
    }
}
