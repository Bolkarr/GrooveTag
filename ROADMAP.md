# GrooveTag roadmap

**Current public build — [1.9.0-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v1.9.0-rc.1)**

[Release history](CHANGELOG.md) · [Test checklist](TODO.md) · [Guide](GUIDE.md)

## Delivered in release candidates

| Milestone | Available | Boundary |
|---|---|---|
| 1.6 | Disc-folder grouping, F9 position matching, Classical editor | Conflicting disc information needs manual review. |
| 1.7 | Queued exports, grouped ReplayGain, artwork comparison and cropping | Queues last for one session. Cancellation waits for active measurements. |
| 1.8 | MP3 synchronized lyrics, saved filters, opt-in change detection | Only GrooveTag timing is replaceable. Watch proposes a reload and leaves files alone. |
| 1.9 | Incremental SQLite cache, parallel metadata reads, reusable tree and search index, thumbnail memory limit | [Measured on generated tracks](PERFORMANCE.md). Storage and desktop performance vary. |

## Next decision — stable readiness

Protecting the collection comes first. Proposed release checks, in priority order.

1. **Prove recovery.** Exercise a disposable multi-disc album on local storage and a Nextcloud mount. Interrupt parallel cover writes, disconnect storage and exhaust free space. Each file must have an identifiable outcome. A failed or partial batch must retain the originals needed for recovery.
2. **Check everyday workflows.** Verify folder selection with collapsed and filtered rows, cover-only imports, both comparison dividers, automatic refresh and F9 placement on offset monitors. Test the Wayland fallback separately.
3. **Test installation and rollback.** Check upgrades from 1.4, custom executable names, Restart now, crashes, clean exits and the second launch. Verify released checksums on clean Linux installations.
4. **Repeat regression checks on main.** RC 2 consolidated all 19 feature branches. Compare future tagged builds with the previous release and retain recovery, folder tree, cover-only and updater tests.

## Planned releases

These are development priorities. Each release needs regression tests before publication. Preserve the single main branch, reviewable changes, original audio and existing keyboard workflows.

| Version | Scope | Acceptance checks |
|---|---|---|
| 2.0 — Integrity | Independent metadata reader, optional album rollback, startup recovery, disk and filesystem checks, external edit detection, timestamp preservation, configurable backups and signed updates | Interrupt a batch and restore original bytes. Refuse tampered releases and avoid overwriting external changes. |
| 2.1 — Online data | Concurrent provider queries, result caching, edition ranking, per-field comparison across providers, highest-resolution candidates, additional image types and multi-album review | Keep provider attribution and respect rate limits. A cover-only selection leaves text unchanged. |
| 2.2 — Jobs and conversion | Persistent pauseable queues, user presets, CPU and storage calibration, estimates, conversion reports, post-export gain, portable art limits, playlists, companion files and gapless CUE splitting | Resume after restart, check boundaries and reverify outputs before reuse. |
| 2.3 — Archive analysis | Cross-format acoustic matches, spectral warnings, AccurateRip and CTDB where applicable, missing and duplicate tracks, artist normalization, quality, lyric and artwork reports, statistics | Use known rips and distinct performances. Surface uncertainty and keep deletion manual. |
| 2.4 — Desktop workflow | Toolbar and shortcut customization, remembered geometry, spreadsheet editing and paste, drag-and-drop organization, context menus, waveform seeking, task manager, progress estimates and themes | Verify filtered paste, keyboard navigation, high DPI and window placement. |
| 2.5 — Automation | Saved conditional action sequences, scheduled verification, CLI batch dry runs, reviewed download-folder organization, settings and metadata migration | Compare dry runs to previews. Require review before changing incoming files. |

## Proposed follow-up

- Test real multi-disc compilations and portable player support for classical tags and Unicode synchronized lyrics.
- Preview ReplayGain group membership before analysis and save export queues across restarts.
- Review folder changes selectively without losing staged edits. Keep monitoring opt-in and read-only.

## Longer-term investigations

- Test additional format variants and hybrid WavPack detection. Require preservation fixtures and a safe refusal path before enabling new writes or conversions.
- Benchmark archive hashing, audit and fingerprint workers on local and network storage. Increase concurrency only where recovery remains reliable.
- Evaluate independent package signing, Flatpak permissions, export destinations without hard links and a documented scripting interface.
- Assess additional lyrics providers for licensing and availability. See the [feature review](FEATURE-REVIEW.md) for comparisons.

[GitHub issues](https://github.com/Bolkarr/GrooveTag/issues) · [Historical milestones](https://github.com/Bolkarr/GrooveTag/milestones) · [Contributing](CONTRIBUTING.md)
