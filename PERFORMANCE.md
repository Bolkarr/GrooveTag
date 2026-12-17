# GrooveTag 1.9 performance checks

The desktop benchmark opens 100 folders containing 100 small FLAC files each. The generated tracks share a 20 ms tone, title, artist and album. Folder scans use the browser worker, file discovery, sorting and installation of the results. They exclude fixture creation, process startup and painting. The filter test repeats those 10,000 loaded rows ten times in memory. It measures matching and collecting indices. Rendering is separate.

## Local measurements

One Linux workspace, three available CPUs, debug test builds. The OS file cache was warm after generating the fixtures. The baseline used the same harness on 1.8 RC 1. Timing varies with competing workloads. A separate compilation overlapped part of the baseline. These results characterize this fixture only.

| Operation | 1.8 RC 1 | 1.9 RC 1 final run |
|---|---:|---:|
| First open | 7.07 s | 4.10 s |
| First reopen | 10.94 s | 0.388 s |
| Second reopen | 7.98 s | 0.394 s |
| Add one file and reopen | 8.58 s | 0.400 s |
| Four searches over 100,000 rows | 26–68 ms | 12–24 ms |

The two reopens reused all 10,000 entries. The incremental scan reused 10,000 and read the new file. An earlier 1.9 development run took 0.65–0.69 s to reopen and 14–74 ms per search. No timing threshold blocks CI on slower machines. The test checks counts and reuse.

## Reproduce

Install the build dependencies and FFmpeg described in [Contributing](CONTRIBUTING.md). Use a clean temporary cache to isolate generated tags.

```sh
XDG_CACHE_HOME="$(mktemp -d)" cargo test --locked library_benchmark -- --ignored --nocapture
```

Linux CI runs this benchmark separately from normal tests. Compare the same profile, storage and workloads. For representative collection testing, include high-resolution embedded artwork, mixed formats, very large lyrics and remote storage.

## Targets still to measure

- Startup under one second, measured from launch to an interactive window.
- Smooth 60 FPS scrolling on a named hardware and display configuration.
- Idle CPU below 1% with folder watch off. Measure watch overhead separately.
- Peak resident memory and artwork cache footprint on large mixed archives.

The current synthetic checks meet the proposed two-second reopen and 100 ms filtering targets. The thumbnail limit controls estimated texture bytes only. It does not cap total process memory. Every modified audio file must still pass verification regardless of performance.
