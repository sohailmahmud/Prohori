# Performance

Measured 2026-11-30 on the build container: Linux x86-64, 4 vCPUs, **no GPU** (Mesa software
rendering under Xvfb), release builds. These are measurements on this machine, not
guarantees. Targets are from the product brief.

Reproduce:

```bash
cargo run --release -p prohori_scanner --example bench_scan -- 1000000
PROHORI_BENCH_DROP_CACHES=1 cargo run --release -p prohori_scanner --example bench_scan -- 1000000  # cold cache; needs privileges
(cd apps/desktop && flutter build linux --release) && scripts/bench_app.sh                          # needs Xvfb, x11-utils, strace
```

All runs use synthetic trees in temporary directories or a fresh fake `HOME`.

## Scanner (read-only engine)

Synthetic tree: 1,000 files per folder in 40 subtrees, every 10th file 512 B, default
concurrency 4.

| Files | Cache | Scan time | Throughput | Peak memory (VmHWM) | Cancel acknowledged |
|---:|---|---:|---:|---:|---:|
| 100,000 | warm | 0.10 s | ~995,000 files/s | 3 MiB | (finished before cancel) |
| 1,000,000 | warm | 0.70 s | ~1,430,000 files/s | 3 MiB | 53 ms |
| 1,000,000 | **cold** (page cache dropped) | **3.01 s** | ~332,000 files/s | **3 MiB** | 53 ms |

Memory does not grow with the number of files (ADR-0004: iterative walk, closed handles,
bounded top-N). Cancellation is checked at every entry.

## Desktop app (release bundle)

`scripts/bench_app.sh`: three cold launches, each in a fresh fake home.

| Measure | Result | Target | Status |
|---|---|---|---|
| Window mapped | 0.13–0.18 s | — | — |
| **First rendered frame** (navigation rail drawn) | **1.62–1.68 s** | < 3 s cold launch | ✅ met (software rendering) |
| Idle CPU, 60 s including a scheduler tick | **0.00%** of one core | minimal | ✅ met |
| Network | Only 2 `AF_UNIX` sockets (X11); **no `AF_INET`/`AF_INET6`** in 75 s under `strace -f` | zero background network | ✅ met |
| Resident memory at idle | **354 MB** (peak 363 MB) | aim < 250 MB | ⚠️ **not met here; dominated by software rendering** |

### About the memory figure
Without a GPU, Flutter renders through Mesa's software rasterizer. In the idle process,
`libLLVM` (59 MB) and `libgallium` (12 MB) belong to that renderer, and the 161 MB of
anonymous memory includes its framebuffers. Switching the software driver changes the total a
lot (llvmpipe 358 MB, softpipe 490 MB) while Prohori's own code is small (engine library 3 MB,
Dart app 5.6 MB). **The 250 MB target has to be measured on a machine with a GPU** before a
release; this is an open item in `docs/release/RELEASE_CHECKLIST.md`.

### Not measured here
- "Dashboard render after data is ready < 1 s": the Overview is part of the first frame above,
  but there is no separate data-ready timestamp.
- macOS and Windows: not built or run.
- Very large real trees (network filesystems, slow disks): the cold-cache synthetic run is the
  closest proxy.
