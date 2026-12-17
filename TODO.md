# GrooveTag to-do list

[Roadmap and current features](ROADMAP.md) · [Contribution guide](CONTRIBUTING.md)

Each section describes remaining work. Check a box after the change is merged and verified. Use the linked tracker for coordination. Versions indicate priority and sequence, with no fixed dates.

## v0.3.0 — Library navigation and selection

[Track progress in #1](https://github.com/Bolkarr/GrooveTag/issues/1)

- [ ] Add File, Edit, View, Playlist, Tools, Options and Help menus, a compact icon toolbar with tooltips and a collapsible tools area (F8).
- [ ] Show the current folder in the title. Remember position, size, panel widths, hidden panels, last directory, theme and compact mode. Offer light and dark themes.
- [ ] Implement an expandable Linux tree with Home, Music, local disks, removable and mounted network shares. Keep siblings visible while changing albums.
- [ ] Add address history, recent folders, favorites, new folder, and an option to show hidden folders.
- [ ] Run recursive scans in the background with progress, cancellation, readable errors and protection against stale results after switching folders.
- [ ] Make columns resizable, reorderable, hideable and persistent. Support header sorting, multi-column sorting, horizontal scrolling and tooltips for truncated values.
- [ ] Distinguish focus from checked tracks. Add Ctrl/Shift range selection, invert, select all, hide selected, show all and a field selector for filtering.
- [ ] Add file-type icons, a focused cell, empty and disabled states, alternating rows, and distinct warnings for unreadable files. Keep text readable without color.
- [ ] Add a context menu with shortcut hints and manual Move Up/Down for list order. Only enable available commands.
- [ ] Show total and selected file counts, durations and sizes, hidden selection count, operation progress and contextual help.
- [ ] Provide two closable and restorable panels for folder and embedded artwork, with independent empty states and drop targets.
- [ ] Produce a downloadable Linux preview build with installation instructions.

**Acceptance** Open a mixed-album directory, select a range, hide it, filter by artist and restore the list. Verify counts and durations and ensure focus changes preserve the batch. Cancel a recursive scan and reopen the app with the previous layout.

## v0.4.0 — Rename and extract tags

Alpha 1 also brings forward editor work from #3 and artwork work from #4. It adds left-aligned rows, a 73-field editor, an ID3 frame index, front cover editing and direct Apply. See [the editor guide](README.md#file-tag-editor). Remaining work includes more format mappings, advanced frame editing and selection navigation.

[Track progress in #2](https://github.com/Bolkarr/GrooveTag/issues/2)

- [x] Add a visual mask builder with insertable tokens, separate rename and import histories, named profiles, and built-in standard, multi-disc and compilation examples.
- [x] Add conductor (%co), composer (%cp) and import skip (%d), including repeated skips. Reject unknown placeholders with an explanation.
- [ ] Add optional sections to the existing fallback, disc folder and format masks. Preview the actual extension and explain missing tags before writing.
- [ ] Add underscores to spaces on import, title and sentence case, language-aware exceptions and consistent case controls across editors.
- [ ] Add track/total formatting to the existing padding, increment, start and reset controls.
- [ ] Add direct file/folder name editing and whole-folder renaming with an explicit policy for artwork, playlists and other sidecar files.
- [ ] Show before/after paths and extracted values in a table. Mark unmatched inputs, duplicates, occupied paths and illegal names. Allow skipping failed rows and revalidate the remaining plan.
- [x] Persist undo records across normal restarts and prevent restoration over modified files.

**Acceptance** Parse `99 - Artist - Title.flac` using `%d - %1 - %2` without changing the track tag. Preview a two-disc move, block an occupied destination and restore the originals after restart.

## v0.5.0 — Single-track and batch editing

[Track progress in #3](https://github.com/Bolkarr/GrooveTag/issues/3)

- [x] Gray out unchecked fields and show common or mixed values. Enable editing via the checkbox.
- [x] Make Tag Editor, Mask Editor, review and restore dialogs movable within the main window.
- [x] Click a header divider once to size the column to its left using all matching rows. Retain manual drag.
- [x] Search LRCLIB for one song, compare recordings, stage plain lyrics and export karaoke timing as a matching LRC without overwriting existing files.
- [x] Add timed scrolling preview, offset adjustment and reviewed batch lyric lookup. Include LRC in sidecar rename planning.
- [x] Support focused and checked editing, title and path, Apply, Cancel with discard confirmation, Save and Previous and Save and Next with boundary states.
- [ ] Prompt before closing the application with unsaved edits.
- [ ] Add a read-only audio inspector with duration, bitrate, VBR, channel mode, sample rate, encoder, codec, MPEG version/layer and available CRC, copyright, private and original flags. Distinguish unknown from false.
- [ ] Give each batch field explicit keep, replace and clear behavior. Show shared and mixed values. Add Select All, Select None, Clear All, Clear Selected and Copy from Focused File.
- [ ] Provide inline table editing, multiline comments, genre and track selectors, mood choices, an unrated option, star ratings and a compilation checkbox.
- [ ] Implement all five editor tabs using the field inventory in ROADMAP.md. Gate writes by format support and preserve unknown frames, multiple values and unrelated artwork.
- [x] Add multiline lyrics editing, text import/export, leading-space removal, clear and optional case changes.
- [ ] Support total tracks and discs independently of display padding. Show fractions such as 9/12 and 3/13 and sort by numeric position.
- [ ] Copy tags to a clipboard, paste to one or all selected files, choose included fields and preview differences. Support arbitrary copy and swap between fields.
- [ ] Add a previewed Remove Tag action for one or many tracks. Keep file deletion separate, with explicit confirmation and Linux Trash support where available.
- [ ] Add custom tags, raw frame inspection, and safe ID3v1-to-editor copying. Preview conflicts before replacing newer values.
- [ ] Add local artwork controls and links in the single-track dialog. Wire playback into the editor once the player is available.

**Acceptance** Edit one track at a time in visible order and stay on the same file after a failed save. Batch-edit only genre across several albums. Verify that titles, track totals, embedded images and unrelated fields survive. Restore the original bytes after tag removal.

## v0.6.0 — File integrity, selection and online track matching

- [x] Verify backup bytes, saved fields, front art, stream properties, encoded audio and decoded samples for tag edits. Recheck installed bytes and roll back on mismatch.
- [x] Show progress and allow stopping between files. Test corrupt input and forced rollback.
- [x] Replace selection buttons with a three-state checkbox aligned over file checkboxes.
- [x] Compare local and online tracks, edit titles, reorder with arrows, map by disc and track, choose fields and fill empty tags only.
- [ ] Expand coverage for unusual multi-stream containers, third-party metadata and filesystem failures.

[Track progress in #4](https://github.com/Bolkarr/GrooveTag/issues/4)

- [x] Add masked Discogs credentials, release and master searches, catalog display and links.
- [ ] Validate authenticated Discogs searches and images against live accounts.
- [ ] Add artist, album and year fields, prefill from focused tags, history, album-only classical search, pagination, stop, transfer progress, and selected file count and time.
- [ ] Compare releases by artist, album, year, label, country, format, catalog number, count, duration, artwork thumbnail, source link and confidence. Format Unicode label lists cleanly.
- [ ] Load one or multiple release tracklists with caching, cancellation, retries and provider-specific rate limits.
- [ ] Map filenames to online titles and track/total values. Select all or none, reorder by drag or arrows, exclude without deleting, edit titles and audition when playback is available.
- [ ] Match using title, disc, position and duration. Flag uncertain matches, conflicts, bonus and missing tracks, partial selections and multi-disc editions.
- [ ] Let users choose titles, numbers, artist, album, year, genre, label, compilation handling, catalog number, comment and notes. Offer fill-empty-only and review export to text.
- [ ] Search alternative covers and choose embedding, JPG export or both. Preview standard and compilation rename profiles alongside tag changes.
- [ ] Evaluate regional Amazon and legacy sources against current API access and terms. Document viable alternatives and decisions.

**Acceptance** Compare two editions, remap a missing track without shifting the others, import only selected fields and leave an excluded local file untouched. Exercise failure and cancellation with offline fixtures.

## v0.7.0 — Online search window and artwork management

[Track progress in #5](https://github.com/Bolkarr/GrooveTag/issues/5)

- [x] Open F9 in a resizable window with selection totals, prefilled fields, album-only search, paging, source links, Stop and track previews.
- [x] Stage metadata and cover art independently. Offer original size or a 500, 800 or 1200 px maximum edge.
- [x] Detect folder, cover and front images in JPEG and PNG. Show dimensions, byte size and an enlarged preview independently for folder and file artwork.
- [ ] Add, drag, remove, save as, copy in either direction, and compare folder and embedded artwork. Confirm deletion of shared folder images separately.
- [ ] Browse online candidates by size and source. Add crop, resize, compression and resolution preferences.
- [ ] Support front, back, booklet, disc and artist images where the format allows. Preserve all unrelated pictures.
- [x] Find missing, low-resolution or inconsistent covers. Allow batch replacement only when absent or improved, scoped by album.

**Acceptance** Start with different folder and embedded images. Replace only the selected front covers, preserve back covers and verify the shared folder image remains unchanged unless requested.

## v0.8.0 — Archive tools and automation

[Track progress in #6](https://github.com/Bolkarr/GrooveTag/issues/6)

- [x] Provide literal and regex replacements, whitespace cleanup, duplicate-space removal, capitalization and reusable sequences of actions.
- [x] Import and export CSV tags, export JSON metadata, album text and an HTML catalog. Preview imports and match by stable paths.
- [x] Metadata JSON restore preview and timestamp-filtered journals with resume and restore for tag-only batches.
- [ ] Extend recovery to moves and artwork. Add safe cleanup for full audio backups.
- [x] Report duplicates, missing fields, inconsistent album data, duplicate or missing numbers and collection statistics.

**Acceptance** Run the same cleanup twice without unintended edits, restore from a backup and resume a deliberately interrupted batch safely.

## v0.9.0 — Format compatibility and playback

[Track progress in #7](https://github.com/Bolkarr/GrooveTag/issues/7)

- [x] Publish the README format matrix and add ALAC and MP4 retention fixtures.
- [ ] Verify APE, Musepack and raw AAC. Investigate safe support for excluded formats.
- [x] Detect ID3v1 and v2.2–v2.4, preserve v2.3 and v2.4 on normal writes, preview conversions and fill missing fields from v1.
- [ ] Investigate opt-in synchronization back to v1 with encoding and truncation warnings.
- [ ] Show unsupported or protected media safely. Test Unicode, multi-value fields, ratings, VBR and artwork retention across containers.
- [x] Play the focused file or selection, stop, go back and forward, and launch an external player. Add preview playback to editing and release matching.
- [x] Create and import M3U and M3U8 playlists. Preview playlist path updates after renaming.

**Acceptance** Test supported formats with generated fixtures, compare decoded audio before and after tag writes, and play a renamed playlist in the expected order.

## v1.0.0 — Stable Linux distribution

[Track progress in #8](https://github.com/Bolkarr/GrooveTag/issues/8)

- [x] Regression tests, 10,000-file scan, simulated low space, recursive cancellation, audio and backup verification, and serialized Undo recovery.
- [ ] Validate physical low-space failures and the complete workflow on fresh desktop installations.
- [x] Ship a user manual, shortcut reference, migration guide, icon and desktop entry.
- [x] Automate checksummed AppImage, Debian and RPM builds with isolated native package tests.
- [ ] Test clean desktop installation and removal with dependencies. Add Flatpak after verifying sandbox access to the library, FFmpeg and providers.

**Acceptance** Install on clean Linux systems and complete a scan, lookup, tag edit, rename, restart and restore with no data loss.

## v1.1.0 — Archive protection and duplicate review

- [x] Local, read-only integrity scans, explicit checksummed baselines, change reports and duplicate comparison.
- [x] Headless verification for use with existing schedulers.
- [x] Optional Chromaprint similarity suggestions and A/B listening.

## Subsequent identification and extensibility work

[Track progress in #9](https://github.com/Bolkarr/GrooveTag/issues/9)

- [x] Add F10 local identification and opt-in AcoustID suggestions for checked tracks.
- [ ] Validate AcoustID with a live application key and additional real recordings.
- [ ] Extend classical music credits and work/movement metadata. Evaluate synchronized LRC lyrics and licensed lyrics providers.
- [x] Add ReplayGain analysis and tag management without re-encoding audio.
- [ ] Design a command-line interface with dry runs, user scripts and a documented plugin interface.

**Acceptance** Identify an untagged test recording with consent, review alternatives, then reproduce the proposed edit with a command-line dry run.

## 1.0 RC 2 additions

- [x] AppImage startup update check, background download, SHA-256 verification, rollback copy and manual controls.
- [x] Batch conversion from approved lossless sources, including MP3 320 and V0, with original and output verification.
- [ ] Add release signing independent of the hosting provider.
- [ ] Test more lossless formats and detect hybrid WavPack before allowing WavPack inputs.

## Conversion and archive priorities

- [x] Compare MP3 packet hashes with a second encode, verify selected metadata and artwork, and export verification reports.
- [x] Add a trusted checksum baseline and periodic, read-only integrity scans.
- [x] Compare duplicate recordings across lossless and lossy formats without automatic deletion.
- [x] Add portable conversion profiles with relative playlists and incremental export.

See [the feature review](FEATURE-REVIEW.md) for further proposals and acceptance criteria.

## Follow-up after 1.3 RC 2

- [ ] Add an optional cover size limit with independent picture verification.
- [ ] Queue multiple export profiles and support filesystems without hard links.
- [ ] Add album grouping for multi-album gain scans and analysis cancellation.

## 1.4 RC 1

- [x] Group loaded tracks by album and folder and export a CSV report.
- [x] Filter the main list by album warnings or track issues without changing checks.
- [x] Preview checked or whole-album artwork changes and prevent resolution downgrades.
- [ ] Combine separate disc folders on request and compare against a selected online release.
- [ ] Add visual similarity checks and manual crop controls.

## 1.4.1 workflow cleanup

- [x] Main playback and batch controls, simpler Tools and Help menus.
- [x] CPU-aware conversion and track gain workers, sibling folder templates and same-folder destinations.
- [x] Keep search, field selection, review and verified writes together. Fetch artwork from the audit.
- [x] Repair stale versioned AppImage names and retain custom names.
- [x] Surface write errors after refresh, log failure details and verify fallback replacements.
- [ ] Validate the specific Nextcloud mount with a disposable album and the new write diagnostics.
- [ ] Benchmark bounded parallel album audits, archive hashing and fingerprint extraction on SSD and network storage.

## 1.4.2 verification and online comparison

- [x] Verify separate per-stream packet and PCM hashes. Test changes to a secondary audio stream.
- [x] Default F9 imports to off. Compare local and provider values and keep cover choice separate.
- [x] Label track reorder controls, add resizing, request parent-centered placement and hide the successful rename path.

## 1.4.3 artwork and online writes

- [x] Offer restart after verified AppImage installation.
- [x] Resize both F9 panes and compare covers with dimensions and byte sizes.
- [x] Draw reorder arrows and remove duplicate title tooltips.
- [x] Run parallel F9 writes, show each stage and retain progress until Close.
- [x] Clean up completed online backups and preserve interrupted batches.
- [x] Refresh checked tracks and displayed covers after saving.
- [x] Copy covers between the folder and checked files.

## 1.4.4 recursive file list

- [x] Replace the Subfolders checkbox with automatic nested scanning.
- [x] Expand, collapse and check folders with matching track counts.
- [x] Keep sorting, filtering and range selection aligned with the file tree.
- [x] Test a genre-only edit across artists, albums and discs.

## 1.5.0 lyrics and automation

- [x] Edit timed LRC, preview playback and save shifted copies.
- [x] Review batch LRCLIB results and move matching lyrics on rename and Undo.
- [x] Preview saved cleanup rules from the command line.
- [x] Keep one verified updater backup through a clean session and center online lookup on GrooveTag.
- [ ] Add native ID3 synchronized frames, saved searches and watched-folder proposals.
