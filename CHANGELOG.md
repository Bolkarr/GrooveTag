# Published releases

Each version links to its GitHub notes and downloads. All versions below are prereleases. See the [guide](GUIDE.md) for current behavior and the [roadmap](ROADMAP.md) for proposed work.

## [2.8.4-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v2.8.4-rc.1) — Places and favorites

- Places now spans the folder pane and shows Home, Downloads and starred folders. Drag the divider to resize Places. Each pane shows scrollbars only when its content overflows.
- Favorites save immediately to favorites.json in the GrooveTag configuration folder. The first launch imports existing favorites from browser.json, even when other preferences are incompatible.
- Tools, folder art and file art stay visible. Removed the View menu, F8 toggle and artwork hide controls.
- Standardized button text and height throughout the application, including Reset edits and the folder controls.

## [2.8.3-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v2.8.3-rc.1) — Editing and parallel processing

- Tag and cover batches default to eight parallel files. Choose 1–16 under Options → Parallel tag writes. Renames stay sequential. Backup, audio verification and recovery checks remain enabled.
- The Tag Editor opens with populated shared values checked. Mixed and empty fields stay unchecked. Close discards pending edits. Save and Previous and Save and Next remain available for individual tracks.
- Browse previews a local JPEG or PNG. Apply reviews the cover change for checked tracks. Columns sits beside Open, folder controls share a row, and Find contains search and watch controls.
- Resize the conversion window to see more destinations. Convert and Cancel share a row. Conversion and ReplayGain start with up to eight workers, limited by available CPUs.
- Online batch completion places Close in the lower right.

## [2.8.2-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v2.8.2-rc.1) — Backup verification and online track comparison

- Tag saves now recheck a backup if the filesystem reports a changed file stamp during verification. GrooveTag accepts the new stamp only after a stable reread matches the original SHA-256. Changed bytes, linked backups and unstable files still stop the save.
- MusicBrainz requests retry transient errors up to four times with increasing delays. Persistent HTTP 503 errors now explain what happened and suggest alternatives.
- In F9, click an album track and use Up or Down to compare adjacent songs. The selection scrolls into view. The on-screen arrow buttons still reorder tracks.

The backup fix was tested with a generated FLAC track and a simulated metadata change. Keep existing recovery files until you have checked the originals.

## [2.8.1-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v2.8.1-rc.1) — System folder tree

The lower-left folder tree now starts at the Linux filesystem root (/). Use + and − to browse drives and folders without scanning music. Click a folder name to load it in Address and the main file list.

Up opens the parent with its immediate folders and audio files. Use Load all subfolders to include nested albums from that view. System roots such as / and /mnt stay in direct browsing mode. Opening an ordinary music folder still loads its nested tracks for batch editing.

## [2.8.0-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v2.8.0-rc.1) — Archive analysis and artwork

The upgrade from 2.3 includes four intermediate development milestones and the 2.8 artwork and peak checks. Only 2.8 RC 1 was packaged in this series.

- 2.4 chooses archive workers using CPU count, available memory and disk type. AVX2-capable x86 CPUs use a specialized fingerprint comparison.
- 2.5 batches spectrum calculations on Vulkan. Each batch starts with a CPU reference check. A detected failure switches the scan to CPU and displays the reason and troubleshooting steps.
- 2.6 adds sampled spectrograms and an advisory for high-rate recordings with little ultrasonic energy.
- 2.7 extends optional Chromaprint matching and adds guidance when comparing two recordings.
- 2.8 flags possible clipping, low-detail artwork and non-square covers, and suggests a cover to inspect among visually similar images.

In Tools → Archive protection enable Spectra and hover over result paths. Select CPU only to skip Vulkan. Integrity hashes and write verification stay on CPU. Findings are advisory. No automatic deletions or cover replacements.

Tested with software Vulkan and a missing driver. Physical GPU performance remains unmeasured.

## [2.3.0-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v2.3.0-rc.1) — Archive analysis and disc checks

Tools → Archive protection now runs up to four workers, compares acoustic fingerprints across small timing shifts and offers optional spectral warnings. Scans remain read-only. Low high-frequency energy can reflect the music or mastering and never proves a transcode.

Tools → Album audit and artwork summarizes storage, play time, formats, lyrics and artwork coverage. Review artist spelling suggestions for checked tracks, then approve any edits through the normal verified write process.

Check CD online compares a complete disc of numbered 16-bit stereo 44.1 kHz FLAC tracks against AccurateRip and CTDB. Only disc layout identifiers leave the computer. This first version checks zero offset only. Other pressings, pregaps and drive offsets can prevent a match.

This is a prerelease. Keep independent backups and review findings before editing.

## [2.2.0-rc.2](https://github.com/Bolkarr/GrooveTag/releases/tag/v2.2.0-rc.2) — Resumable exports and verified CUE splitting

F9 opens a separate desktop window again. Drag the title bar or resize from the edges. On Wayland the desktop controls initial placement.

Save an export queue, pause between files and restore it after restarting. Restored jobs recheck finished audio and refuse changed sources or conflicting outputs. Save the queue before starting if you want to resume later.

Profiles now remember worker count, track ReplayGain, artwork limits and matching LRC lyrics. Suggest workers samples source read speed. Progress shows verified outputs and approximate time remaining.

Split a single mono or stereo FLAC with a matching UTF-8 CUE into numbered FLAC tracks. GrooveTag verifies each decoded sample range before publishing the new folder. Only continuous INDEX 01 layouts starting at zero are supported.

This is a prerelease. Keep independent backups. Conversion never replaces your originals.

## [2.1.0-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v2.1.0-rc.1) — Combined album search and update restart

Use F9 → Combined to search iTunes and MusicBrainz concurrently, plus Discogs if configured. Load two editions and use the field menus to compare and combine values. Track fields require a unique disc and track match. Review one album folder at a time, with CD subfolders grouped together.

High resolution requests larger front artwork with a standard-size fallback. MusicBrainz back covers can be saved separately. A ten-minute memory cache speeds up repeat searches and track requests.

Help → Restart now appears only after a successful AppImage update. The existing status bar shortcut remains available. Both verify the replacement before reopening your music folder.

This is a prerelease. Keep independent backups and check the review before applying changes.

## [2.0.0-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v2.0.0-rc.1) — Verified saves and recovery

GrooveTag 2.0 RC 1 adds optional batch rollback, modification time preservation and Undo retention for F9 and To files. Reopen the affected folder to review interrupted saves. Rollback is best effort and skips externally changed files. Keep independent backups.

FFmpeg now checks encoded packets and decoded audio in one pass per stream. FFprobe independently checks changed artist, title and album values on MP3 and FLAC. The generated eleven-track FLAC cover test took 3.94 s versus 5.00 s in 1.9 on one Linux workspace.

Each Linux package has a Sigstore bundle. The 2.0 AppImage updater verifies the exact tagged release workflow and downloads a pinned Cosign helper once (about 148 MB). Older updaters use their existing checksum checks for this upgrade.

## [1.9.0-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v1.9.0-rc.1) — Faster library browsing and filtering

GrooveTag now caches metadata in a local SQLite database. Opening a folder still checks the directory tree and file attributes. New or changed tracks are read in parallel. Folder layouts, normalized search text and recently viewed artwork are reused in memory. Archive verification, conversion checks and audio comparisons still read real files. When writing from a cached listing, GrooveTag compares the cached fields with the verified backup before editing.

In Options, adjust Scan workers and Thumbnail cache (MiB). The default is up to four scan workers and 24 MiB of thumbnail textures. Try one worker on slow storage. Set the thumbnail limit to zero to disable reuse.

Cache metadata on disk is on by default. The private database under $XDG_CACHE_HOME/groovetag or ~/.cache/groovetag includes paths and tags, which can contain lyrics. It can retain entries for moved or deleted tracks. Disable the option, use Clear metadata cache and refresh for a fresh read. The cache contains no audio or artwork bytes. Unavailable or damaged caches fall back to reading files.

## [1.8.0-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v1.8.0-rc.1) — Synchronized MP3 lyrics, saved searches and folder watch

In F5 → Lyrics, open a matching LRC file or edit timing from a search result. For a single MP3, choose Embed / replace GrooveTag SYLT only and confirm Write timed lyrics now. This saves timing separately from staged edits. Plain lyrics are preserved. Open GrooveTag SYLT reads the embedded timing. ID3v2.3 and v2.4 use milliseconds. Existing third-party or multiple SYLT frames block replacement. Use LRC for other formats. Keep a backup before editing.

Open Find, choose a field and enter filter text, then use Saved searches → Save current filter. Restoring a search clears hidden-row and audit filters. Previously checked tracks remain checked. Settings persist on normal exit.

Watch checks the open tree every 30 seconds while the main window is idle. Review new, changed and missing paths before deciding to reload. Reload discards staged edits and selection. Monitoring stops when you change folders or exit. It never writes music or downloads tags. Changes are detected from filesystem metadata, so use archive verification for content checks.

## [1.7.0-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v1.7.0-rc.1) — Portable export queue, album gain and artwork

In Convert, load a profile, check the preview and choose Add preview to queue. Repeat with another destination, then run the queued exports. Each entry keeps its planned files and settings. The queue runs in order using parallel workers within each entry. Conflicts or failed verification stop later entries. Completed files stay in place. Closing the window clears pending plans.

In ReplayGain choose Calculate album gain and Separate by folder, album and album artist. Numbered CD and Disc folders share their parent. Review group membership first. Cancel stops scheduling and discards results after active measurements finish.

In Album audit and artwork select a source, enter pixels to trim from each edge and press Crop preview. Reload the source to reset. Crops use PNG. Check the resulting dimensions before export or embedding. Similar brightness warnings are approximate and never choose a replacement automatically.

## [1.6.0-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v1.6.0-rc.1) — Multi-disc matching and classical tags

Open the parent album in Album audit and artwork and enable Combine CD / Disc folders. Sibling CD 1, CD 02 or Disc 2 folders with matching album titles can be reviewed together. In F9 enable Match disc and track numbers and Use CD / Disc folders to infer missing disc numbers for matching. Conflicting numbers block import. Review the mapping before applying. Folder inference alone leaves tags unchanged.

Use F5 → Classical for composer, conductor, work, movement, movement number, movement total and soloist. The five new fields use named MP3 text frames and Vorbis comments on FLAC. Older 77-field journals still restore their original fields.

## [1.5.0-rc.2](https://github.com/Bolkarr/GrooveTag/releases/tag/v1.5.0-rc.2) — Safer batch recovery

GrooveTag now estimates staging and rollback space for simultaneous writes on each filesystem. F9 and To files check the journal and every saved file and backup for changes before removing any originals. Stopping retains recovery data even if all workers finish. Uninterrupted, verified batches still clean up their own temporary backups.

All previous releases are preserved in the history of the single main branch. This is a release candidate. Test with copies before editing a collection, especially on a sync mount.

## [1.5.0-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v1.5.0-rc.1) — Timed lyrics and automation

Edit and shift UTF-8 LRC timestamps, follow playback and save a new timed copy. Review batch LRCLIB matches before saving. Matching LRC files follow rename and Undo. Preview rules as JSON Lines with `--preview-rules`. F9 centers relative to GrooveTag on X11 and uses an in-app fallback on Wayland. The updater keeps one recognized rollback copy until the next launch after a clean exit of the updated build at the same path.

## [1.4.4-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v1.4.4-rc.1) — Recursive file tree

Browse nested artist, album and disc folders automatically. Check a branch or all matching tracks, including collapsed descendants. Sorting stays within folders. Filters preserve earlier checks outside the results.

## [1.4.3-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v1.4.3-rc.1) — Artwork comparison and parallel saves

Drag both dividers in F9 and compare current and online covers with dimensions and sizes. Copy art between the folder and checked files. F9 and To files show progress for up to four workers and refresh the selection and artwork. Complete success removes that batch’s temporary recovery files. Restart now opens the updated AppImage.

## [1.4.2-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v1.4.2-rc.1) — Cover verification and field selection

Compare encoded packets and decoded samples separately per audio stream and verify the installed file. Compare eleven fields side by side in F9, starting unchecked. Choose all fields, individual fields or just the cover.

## [1.4.1-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v1.4.1-rc.1) — Main window shortcuts

Use the playback controls, Convert and ReplayGain from the toolbar. Choose conversion workers and destination names. Review and apply online changes in one window. Find covers from the audit tool. Standard AppImage filenames follow the installed version.

## [1.4.0-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v1.4.0-rc.1) — Album audit

Inspect album consistency and artwork, export a report, resize covers and embed reviewed images.

## [1.3.0-rc.2](https://github.com/Bolkarr/GrooveTag/releases/tag/v1.3.0-rc.2) — Portable libraries

Reuse export profiles and naming masks, verify incremental exports and create relative playlists. Measure track or album ReplayGain for MP3 and FLAC.

## [1.2.0-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v1.2.0-rc.1) — Recording identification

Generate local fingerprints in F10 or opt into AcoustID matching. Search by barcode and rank editions in F9 with MusicBrainz and Discogs.

## [1.1.0-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v1.1.0-rc.1) — Archive protection

Save a baseline, review duplicate candidates and schedule read-only checks with `--verify-archive`.

## [1.0.0-rc.3](https://github.com/Bolkarr/GrooveTag/releases/tag/v1.0.0-rc.3) — Conversion verification

Compare decoded samples for lossless outputs. Decode MP3 outputs and compare audio packets against a repeat encode. This checks repeatability. It cannot measure perceived quality.

## [1.0.0-rc.2](https://github.com/Bolkarr/GrooveTag/releases/tag/v1.0.0-rc.2) — Updates and conversion

Check GitHub at AppImage startup. Convert eligible lossless sources to lossless formats or several MP3 presets.

## [1.0.0-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v1.0.0-rc.1) — Linux packaging

Add experimental Debian and RPM packages alongside AppImage, an offline guide and preflight checks.

## [0.9.0-alpha.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v0.9.0-alpha.1) — Playback and playlists

Play and queue tracks, load and remap playlists and inspect legacy MP3 tags.

## [0.8.0-alpha.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v0.8.0-alpha.1) — Archive tools

Apply cleanup rules, exchange metadata through CSV and JSON, and review interrupted tag edits through journal history.

## [0.7.0-alpha.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v0.7.0-alpha.1) — Online search

Open a dedicated F9 release search, load album tracks and review track order.

## [0.6.0-alpha.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v0.6.0-alpha.1) — File integrity

Verify audio during tag edits and select tracks from the file list header.

## [0.5.0-alpha.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v0.5.0-alpha.1) — Lyrics and editing

Search LRCLIB, inspect inactive fields, move editor windows and fit columns to their contents.

## [0.4.0-alpha.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v0.4.0-alpha.1) — Detailed tag editor

Edit extended fields, embed and display covers and use Apply directly in the editor.

## [0.3.0-alpha.3](https://github.com/Bolkarr/GrooveTag/releases/tag/v0.3.0-alpha.3) — Library navigation

Browse music folders and download a Linux AppImage.
