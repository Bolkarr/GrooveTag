# GrooveTag roadmap

**Current public build — [2.8.4-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v2.8.4-rc.1)**

[Release history](CHANGELOG.md) · [Test checklist](TODO.md) · [Guide](GUIDE.md)

## Delivered in release candidates

The 2.8 RC 1 download includes all five milestones since 2.3. The [changelog](CHANGELOG.md) lists actual published builds. The [test checklist](TODO.md) separates verified behavior from hardware and recovery tests still needed.

| Milestone | Available | Boundary |
|---|---|---|
| 1.6 | Disc-folder grouping, F9 position matching, Classical editor | Conflicting disc information needs manual review. |
| 1.7 | Queued exports, grouped ReplayGain, artwork comparison and cropping | Queues last for one session. Cancellation waits for active measurements. |
| 1.8 | MP3 synchronized lyrics, saved filters, opt-in change detection | Only GrooveTag timing is replaceable. Watch proposes a reload and leaves files alone. |
| 1.9 | Incremental SQLite cache, parallel metadata reads, reusable tree and search index, thumbnail memory limit | [Measured on generated tracks](PERFORMANCE.md). Storage and desktop performance vary. |
| 2.0 | Signed updates, pending save review, optional rollback, retained originals and modification times | Independent metadata checks cover artist, title and album in MP3 and FLAC. Test additional formats and filesystems. |
| 2.1 | Combined catalog search, cached results, field sources, album folder review, larger covers and Help restart | Back covers export separately. Test more live catalogs and complex editions. |
| 2.2 | Saved export queues, pause and resume, worker suggestions, estimates, track gain, artwork limits, LRC and checked CUE splits | Single-image FLAC and continuous INDEX 01 only. Save plans explicitly. |
| 2.3 | Parallel archive checks, spectral advisories, fingerprint alignment, spelling previews, coverage statistics and online CD checks | Zero-offset stereo FLAC discs only. Validate additional pressings and drive offsets. |
| 2.4 | Adaptive archive workers and AVX2 comparison | Check storage manually on mixed mounts. |
| 2.5 | Vulkan spectral batches with visible CPU fallback | Test dedicated and integrated GPUs. |
| 2.6 | Sampled spectrograms and high-rate advisories | First channel only. |
| 2.7 | Longer audio alignment and comparison guidance | Review matches manually. |
| 2.8 | Artwork candidate ranking and peak warnings | Minimalist covers and loud masters can trigger warnings. |
| 2.8.1 | System folder tree, direct parent browsing and recursive album loading | Only mounted filesystems are available. |
| 2.8.4 | Resizable Places, immediate favorite saves and consistent buttons | Migration requires saved paths in the same Linux configuration directory |
| 2.8.3 | Adjustable parallel writes, simplified tag and cover editing, resizable conversion preview | Renames stay sequential |
| 2.8.2 | Verify changed backup stamps, retry MusicBrainz outages and navigate album tracks by keyboard | Test additional mounted filesystems. |

## Next decision — stable readiness

Protecting the collection comes first. Proposed release checks, in priority order.

1. **Prove recovery.** Exercise a disposable multi-disc album on local storage and a Nextcloud mount. Interrupt parallel cover writes, disconnect storage and exhaust free space. Each file must have an identifiable outcome. A failed or partial batch must retain the originals needed for recovery.
2. **Check everyday workflows.** Verify folder selection with collapsed and filtered rows, cover-only imports, both comparison dividers, automatic refresh and F9 placement on offset monitors. Test the Wayland fallback separately.
3. **Test installation and rollback.** Check upgrades from 1.4, custom executable names, Restart now, crashes, clean exits and the second launch. Verify released checksums on clean Linux installations.
4. **Repeat regression checks on main.** Compare future tagged builds with the previous release and retain recovery, folder tree, cover-only and updater tests.

The [maintainability review](ARCHITECTURE.md) prioritizes keeping online reviews intact on failed preflight, isolating save and recovery decisions, then moving single-track verification off the UI thread.

## Planned releases

These are development priorities. Each release needs regression tests before publication. Preserve the single main branch, reviewable changes, original audio and existing keyboard workflows.

| Priority | Scope | Acceptance checks |
|---|---|---|
| Hardware validation | Test integrated and discrete Vulkan devices, lost devices and CPU-only systems | Compare results, fallback messages, elapsed time and memory against CPU runs. |
| Desktop workflow | Toolbar and shortcut customization, remembered geometry, spreadsheet editing and paste, drag-and-drop organization, context menus, waveform seeking, task manager, progress estimates and themes | Verify filtered paste, keyboard navigation, high DPI and window placement. |
| Automation | Saved conditional action sequences, scheduled verification, CLI batch dry runs, reviewed download-folder organization, settings and metadata migration | Compare dry runs to previews. Require review before changing incoming files. |

## Proposed follow-up

- Test real multi-disc compilations and portable player support for classical tags and Unicode synchronized lyrics.
- Preview ReplayGain group membership before analysis and test export recovery on slow removable storage.
- Review folder changes selectively without losing staged edits. Keep monitoring opt-in and read-only.

## Longer-term investigations

- Test additional format variants and hybrid WavPack detection. Require preservation fixtures and a safe refusal path before enabling new writes or conversions.
- Benchmark archive hashing, audit and fingerprint workers on local and network storage. Increase concurrency only where recovery remains reliable.
- Evaluate independent package signing, Flatpak permissions, export destinations without hard links and a documented scripting interface.
- Assess additional lyrics providers for licensing and availability. See the [feature review](FEATURE-REVIEW.md) for comparisons.

[GitHub issues](https://github.com/Bolkarr/GrooveTag/issues) · [Historical milestones](https://github.com/Bolkarr/GrooveTag/milestones) · [Contributing](CONTRIBUTING.md)

## Research after hardware validation

Potential 3.x experiments include local transcription, timestamped karaoke lyrics, music classification and vocal separation. These are proposals without a release date. Evaluate licensing, offline operation, resource use and CPU alternatives before committing to a provider or model.
