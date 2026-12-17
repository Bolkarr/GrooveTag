# GrooveTag release checklist

Checked items are available in a public prerelease. Open items are proposed work. See [release history](CHANGELOG.md) and [milestone goals](ROADMAP.md).

## Available through 1.5 RC 1

- [x] Browse recursive folders, select branches, filter files and resize columns.
- [x] Edit checked tags, import and rename by mask, embed artwork and inspect legacy ID3.
- [x] Compare online metadata and cover art, reorder tracks and apply selected changes inside F9.
- [x] Verify staged audio and installed files, report parallel progress and refresh saved metadata.
- [x] Play tracks, manage playlists, audit albums and compare archive baselines and duplicates.
- [x] Identify recordings, rank editions and copy artwork between files and folders.
- [x] Convert eligible lossless sources with verification, export portable profiles and calculate ReplayGain.
- [x] Search lyrics, edit timed sidecars, include matching LRC in rename and preview rules from the command line.
- [x] Package AppImage, DEB and RPM. Offer AppImage update, restart and limited rollback.

- [x] Consolidate development on main and preserve release history.
- [x] Test concurrent disk space estimates, late cancellation and changes to files or journals before cleanup.

## 1.5 release checks

- [ ] Reproduce an eleven-track FLAC cover-only save on a disposable Nextcloud album. Verify every cover, untouched field and audio digest after reopening.
- [ ] Force a worker error, cancellation, read-only folder, disconnection and low disk space. Confirm recovery data survives and unrelated backups remain intact.
- [ ] Check header and folder selection across multiple artists, discs, filters and collapsed rows. Compare the preview with actual writes.
- [ ] Exercise F9 by button and key on X11 and Wayland with multiple monitors and mixed scaling. Check both dividers and compare long track lists.
- [ ] Test update and rollback after a crash and two normal launches. Preserve custom paths, modified backups and unrelated files.
- [ ] Check LRC timing, same-stem conflicts, Undo and rule previews on Unicode paths. Confirm previews leave the library unchanged.
- [ ] Test live catalog lookups and AcoustID with a private application key. Record provider failures without exposing credentials.
- [ ] Verify package installation, upgrades and removal on clean desktops.

## Proposed follow-up

- [ ] 1.6 — Group discs explicitly and test missing tracks, repeated titles, compilations and classical credits.
- [ ] 1.7 — Queue export profiles and verify each destination, including interrupted transfers.
- [ ] 1.7 — Add per-album ReplayGain grouping and cancellation during analysis.
- [ ] 1.7 — Compare similar covers, crop manually and verify exported and embedded picture sizes.
- [ ] 1.8 — Test synchronized ID3 frame writing against independent readers and retain LRC support.
- [ ] 1.8 — Save searches and preview watched-folder changes before applying them.
- [ ] Investigate signing, Flatpak, storage compatibility, WMA support and hybrid WavPack detection.
- [ ] Benchmark concurrency on SSD and network libraries before expanding worker pools.
