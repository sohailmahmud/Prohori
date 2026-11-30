//! Scanner benchmark on a synthetic tree (never real user data).
//!
//! cargo run --release -p prohori_scanner --example bench_scan -- <files> [concurrency]
//!
//! Builds `<files>` empty-or-small files in a fresh temp directory (1,000 files
//! per folder, folders grouped in 40 top-level subtrees), then reports:
//! scan wall time and throughput, peak resident memory (VmHWM) and
//! time-to-acknowledge cancellation. The tree is deleted afterwards.

use std::io::Write;
use std::time::{Duration, Instant};

use prohori_core::{CancelToken, ScanOptions, ScanStatus};
use prohori_filesystem::validate_scan_root;

fn proc_kib(field: &str) -> Option<u64> {
    let s = std::fs::read_to_string("/proc/self/status").ok()?;
    s.lines()
        .find(|l| l.starts_with(field))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

fn main() {
    let files: usize = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(100_000);
    let concurrency: usize = std::env::args()
        .nth(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| ScanOptions::default().concurrency);
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().join("tree");

    let t = Instant::now();
    let per_dir = 1_000;
    let dirs = files.div_ceil(per_dir);
    let mut made = 0;
    for d in 0..dirs {
        let dir = root.join(format!("top{:02}/d{d:05}", d % 40));
        std::fs::create_dir_all(&dir).expect("mkdir");
        for f in 0..per_dir.min(files - made) {
            let mut fh = std::fs::File::create(dir.join(format!("f{f:04}"))).expect("create");
            if f % 10 == 0 {
                fh.write_all(&[7u8; 512]).expect("write");
            }
            made += 1;
        }
    }
    println!(
        "built {made} files in {dirs} folders: {:.1}s",
        t.elapsed().as_secs_f64()
    );

    // Optional cold-cache run (Linux, needs privileges): PROHORI_BENCH_DROP_CACHES=1
    if std::env::var_os("PROHORI_BENCH_DROP_CACHES").is_some() {
        let _ = std::process::Command::new("sync").status();
        match std::fs::write("/proc/sys/vm/drop_caches", "3") {
            Ok(()) => println!("page cache dropped: cold-cache scan"),
            Err(e) => println!("could not drop caches ({e}): warm-cache scan"),
        }
    } else {
        println!("warm-cache scan (tree was just written)");
    }
    let rss_before = proc_kib("VmRSS:").unwrap_or(0);
    let root_v = validate_scan_root(&root).expect("root");
    let opts = ScanOptions {
        concurrency,
        ..ScanOptions::default()
    };
    let t = Instant::now();
    let report = prohori_scanner::scan(&root_v, &opts, &CancelToken::new(), |_| {}).expect("scan");
    let secs = t.elapsed().as_secs_f64();
    assert_eq!(report.status, ScanStatus::Completed);
    assert_eq!(report.totals.files as usize, made);
    println!(
        "scan: {} files, {} folders in {secs:.2}s ({:.0} files/s), concurrency {concurrency}",
        report.totals.files,
        report.totals.directories,
        report.totals.files as f64 / secs
    );
    println!(
        "memory: RSS before scan {} MiB, peak (VmHWM) {} MiB",
        rss_before / 1024,
        proc_kib("VmHWM:").unwrap_or(0) / 1024
    );

    // Cancellation: request it 150 ms into a scan, time until scan() returns.
    let cancel = CancelToken::new();
    let c2 = cancel.clone();
    let started = Instant::now();
    let requested = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        c2.cancel();
        Instant::now()
    });
    let r = prohori_scanner::scan(&root_v, &opts, &cancel, |_| {}).expect("scan");
    let returned = Instant::now();
    let requested = requested.join().expect("join");
    if r.status == ScanStatus::Cancelled {
        println!(
            "cancel: acknowledged {} ms after request ({} files measured before stopping)",
            returned.saturating_duration_since(requested).as_millis(),
            r.totals.files
        );
    } else {
        println!(
            "cancel: scan finished in {} ms, before the 150 ms cancel",
            started.elapsed().as_millis()
        );
    }
}
