# GrooveTag performance checks

## 2.8 RC 1 measurements

One local debug run on 10,000 generated FLAC files took 8.44 s cold and 0.63–0.75 s for three cached passes. Four filters over 100,000 rows took 15–25 ms each. Use an isolated writable XDG_CACHE_HOME. A run without a writable cache failed the cache-hit assertion. Machine load and storage vary between runs.

The software Vulkan FFT test compared two windows against CPU transforms. A missing driver forced two batches onto CPU and produced matching energy totals with a visible error status. These checks establish behavior only. No hardware speedup has been measured.

For physical devices, scan the same directory with Spectra on and a fixed worker count. Alternate CPU only and automatic Vulkan runs. Record the adapter shown, driver, elapsed time, peak memory, report differences and fallback messages. Check file and PCM hashes independently. Keep cold and warm cache results separate.

## 2.3 archive verification

Four generated six-second FLAC files took 711 ms serially and 451 ms with three workers and spectral analysis in one local debug run. Both scans yielded identical baseline file entries. The second pass may benefit from the filesystem cache. Repeat with `cargo test --locked parallel_matches_serial -- --nocapture`. Measure representative albums and storage before choosing worker counts.

## 2.1 combined search

The opt-in live_combined test searched iTunes and MusicBrainz for Abbey Road in parallel. One run returned 24 rows in 979 ms on the first query and the same count in 0.25 ms on the repeat. This measures query and result handling before rendering. Network latency and catalog contents vary. Run `cargo test --locked live_combined -- --ignored --nocapture` to repeat with network access. The in-memory metadata cache reuses up to 48 entries for ten minutes. Artwork downloads are separate.

## 2.0 verification and scan results

The isolated cover_only_album_batch_and_selected_fields test took 5.00 s on 1.9 and 3.94 s on 2.0, about 21% less elapsed time in one pair of runs including fixture setup. A single-stream edit now uses four verification processes instead of six. Packet and PCM hashes use separate outputs.

The same library benchmark took 3.79 s on first open, 0.421 and 0.464 s on reopens, 0.425 s after adding a track and 12–21 ms per search. Cached scans were slightly slower in this run. All expected cache hits were present. Repeat on the target filesystem before drawing conclusions.

## Earlier comparisons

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
