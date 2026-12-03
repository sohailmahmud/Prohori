//! Test helpers shared by the engine tests.

use std::path::Path;

use prohori_discovery::DetectContext;
use prohori_platform::{Environment, TargetOs};

/// An environment for the OS the tests run on, with `home` as the home folder
/// (`HOME` on Linux and macOS, `USERPROFILE` on Windows). Building a Linux
/// environment on Windows would make every Windows path look relative.
pub(crate) fn host_env(home: &Path) -> Environment {
    let os = TargetOs::current().expect("tests run on a supported OS");
    let var = if os == TargetOs::Windows {
        "USERPROFILE"
    } else {
        "HOME"
    };
    Environment::new(os).with_var(var, home.as_os_str())
}

pub(crate) fn host_ctx(home: &Path) -> DetectContext {
    DetectContext::new(host_env(home))
}

/// Component-wise suffix match that works with `/` and `\` separators.
pub(crate) fn path_ends_with(path: &str, rel: &str) -> bool {
    Path::new(path).ends_with(rel)
}
