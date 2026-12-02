//! Read-only Docker disk usage via the official CLI (`docker system df`).

use prohori_adapters::docker;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DockerUsageRowDto {
    pub kind: String,
    pub total: String,
    pub active: String,
    pub size: String,
    pub reclaimable: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DockerUsageDto {
    /// True when Docker answered; `rows` then hold its figures verbatim.
    pub available: bool,
    /// Why Docker could not be read, when `available` is false.
    pub message: Option<String>,
    pub rows: Vec<DockerUsageRowDto>,
    pub docker_path: Option<String>,
    pub checked_at_ms: i64,
    pub source_url: String,
    pub prune_doc_url: String,
}

/// Ask the Docker CLI for its disk usage. Never changes anything.
pub fn docker_disk_usage() -> DockerUsageDto {
    let env: Vec<(String, std::ffi::OsString)> = std::env::vars_os()
        .filter_map(|(k, v)| k.into_string().ok().map(|k| (k, v)))
        .collect();
    let checked_at_ms = prohori_core::now_utc_ms();
    let base = |available, message, rows, docker_path| DockerUsageDto {
        available,
        message,
        rows,
        docker_path,
        checked_at_ms,
        source_url: docker::DF_DOC.to_owned(),
        prune_doc_url: docker::PRUNE_DOC.to_owned(),
    };
    match docker::disk_usage(&env, docker::DEFAULT_TIMEOUT) {
        Ok(u) => base(
            true,
            None,
            u.rows
                .into_iter()
                .map(|r| DockerUsageRowDto {
                    kind: r.kind,
                    total: r.total,
                    active: r.active,
                    size: r.size,
                    reclaimable: r.reclaimable,
                })
                .collect(),
            Some(u.docker_path),
        ),
        Err(e) => base(false, Some(e.to_string()), Vec::new(), None),
    }
}
