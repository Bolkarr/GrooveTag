# GrooveTag release checklist

Checked items are available in a public prerelease. Open items are proposed work. See [release history](CHANGELOG.md) and [milestone goals](ROADMAP.md).

## Available through 1.8 RC 1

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

## Stable release checks

- [ ] Reproduce an eleven-track FLAC cover-only save on a disposable Nextcloud album. Verify every cover, untouched field and audio digest after reopening.
- [ ] Force a worker error, cancellation, read-only folder, disconnection and low disk space. Confirm recovery data survives and unrelated backups remain intact.
- [ ] Check header and folder selection across multiple artists, discs, filters and collapsed rows. Compare the preview with actual writes.
- [ ] Exercise F9 by button and key on X11 and Wayland with multiple monitors and mixed scaling. Check both dividers and compare long track lists.
- [ ] Test update and rollback after a crash and two normal launches. Preserve custom paths, modified backups and unrelated files.
- [ ] Check LRC timing, same-stem conflicts, Undo and rule previews on Unicode paths. Confirm previews leave the library unchanged.
- [ ] Test live catalog lookups and AcoustID with a private application key. Record provider failures without exposing credentials.
- [ ] Verify package installation, upgrades and removal on clean desktops.

## 1.6 through 1.8

- [x] Combine disc folders on request and block conflicting disc tags.
- [x] Exercise all 82 fields on MP3 and FLAC fixtures.
- [x] Queue exports, test output collisions and preserve completed files.
- [x] Group ReplayGain by album and support cancellation after active work.
- [x] Crop covers and reopen images to check dimensions.
- [x] Verify Unicode synchronized lyrics with Mutagen and preserve plain lyrics after tag changes.
- [x] Save filters and report changes without editing watched folders.
- [ ] Test partial compilations and physical karaoke players.
- [ ] Exercise Watch across a temporary network disconnect and reconnect.
- [ ] Investigate signing, Flatpak, storage compatibility, WMA support and hybrid WavPack detection.
- [ ] Benchmark concurrency on SSD and network libraries before expanding worker pools.
