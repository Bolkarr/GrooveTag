# GrooveTag release checklist

Checked items are available in a public prerelease. Open items are proposed work. See [release history](CHANGELOG.md) and [milestone goals](ROADMAP.md).

## Maintainability follow-up

See the [architecture review](ARCHITECTURE.md) for acceptance checks.

- [ ] Preserve online review choices after rejected saves and require revalidation.
- [ ] Separate worker count, retention and completion handling with lifecycle tests.
- [ ] Move sequential editor verification off the UI thread while preserving navigation.
- [ ] Extract shared artwork processing and name ReplayGain fields.
- [ ] Protect settings compatibility with fixtures and test cancellation per task.

## Available through 2.8 RC 1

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

## 1.9 performance

- [x] Measure generated cold, warm and incremental scans and filter 100,000 rows in CI.
- [x] Verify cache invalidation, corrupt database fallback, cancellation, linked file skipping and byte-identical Undo.
- [x] Test thumbnail reuse, replacement and disabling. Reuse unfiltered folder projections while retaining live selections.
- [ ] Measure startup, idle CPU, scrolling and memory on representative desktops.
- [ ] Compare scan worker settings on slow storage and large mixed libraries.

## 2.0 integrity

- [x] Verify packet and sample hashes together and cross-check changed core MP3 and FLAC fields.
- [x] Add interrupted save review, optional rollback, time preservation and backup retention.
- [x] Require tagged workflow signatures for subsequent AppImage updates.
- [ ] Extend independent checks to additional fields and containers. Test power loss on removable and mounted storage.

## 2.1 online review

- [x] Search providers concurrently and cache successful metadata responses.
- [x] Choose a source per field and reject ambiguous disc and track mappings.
- [x] Review by folder, request high-resolution fronts and export available back covers.
- [x] Show Restart now in Help after a verified installation.
- [ ] Check authenticated Discogs results and multi-disc compilations across catalogs.

## 2.2 conversion

- [x] Save and restore plans, recheck outputs, pause between jobs and estimate completion.
- [x] Store portable options in profiles and verify track gain, resized artwork and matching lyrics.
- [x] Split continuous single-file FLAC CUE albums and verify decoded ranges.
- [ ] Test removable storage, additional companion types, multi-file sheets and pregap policies.

## 2.3 archive analysis

- [x] Compare parallel and serial hashes, detect shifted fingerprints and report spectral advisories.
- [x] Show artist spelling previews, bitrate, lyrics, artwork and archive totals.
- [x] Test zero-offset checksums on generated audio and query public AccurateRip and CTDB records.
- [ ] Validate end to end on known physical rips and add offset searches, pregap handling and other lossless containers.

See the [workflow plan](ROADMAP.md#planned-releases) for the next engineering priorities.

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

## 2.4 through 2.8

- [x] Run 81 offline tests, the 10,000-file benchmark and five live tests including the 2.3 AppImage upgrade. The live MusicBrainz request passed after retries.
- [x] Verify release signatures, checksums, the packaged desktop window and DEB/RPM installation and removal.
- [x] Check sampled clipping, high-rate advisories, thumbnail contrast and long fingerprint offsets.

- [x] Compare serial and parallel archive hashes, long and short fingerprint offsets, and software Vulkan against CPU spectra.
- [x] Force a missing Vulkan driver and compare both fallback batches against CPU output.
- [ ] Benchmark real Intel, AMD and NVIDIA devices, test device removal and measure network mounts.
- [ ] Evaluate artwork recommendations and sampled audio warnings against a labeled collection.
