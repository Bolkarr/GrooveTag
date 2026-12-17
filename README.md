# GrooveTag 1.5.0 RC 1

[Offline manual, shortcuts and migration guide](GUIDE.md) · Also available under Help → Offline user guide.

A Linux music tag editor written in Rust with egui, Lofty and rust-id3. GPL-3.0-or-later. Independent project inspired by Tag&Rename.

![GrooveTag rename view](UI.png)

## Timed lyrics and automation in 1.5

Use **F5 → Lyrics** to edit LRC timestamps, preview playback and shift timing. **Tools → Batch timed lyrics** searches LRCLIB for checked songs and saves reviewed matches. Try the read-only cleanup command in the [guide](GUIDE.md#timed-lyrics-and-automation). The online window now corrects its position after opening. The AppImage retains one verified rollback through the first clean session.

## Folder tree in 1.4.4

The main list groups tracks by their actual folder hierarchy. Click a folder name to collapse or expand it. Check a folder to select its matching descendants, including collapsed albums and discs. See [Batch editing a collection](GUIDE.md#batch-editing-a-collection).

## Artwork and parallel saves in 1.4.3

F9 compares embedded and downloaded artwork under the tag values. Drag either divider to adjust the layout. **To files** copies folder artwork to checked files and **To folder** saves the current image as Cover.jpg or another new image name. F9 and To files verify up to four files concurrently. Once all files pass, the temporary batch backups are removed and Undo is unavailable for that batch. Incomplete batches retain recovery files.

## Cover verification and F9 in 1.4.2

GrooveTag now obtains packet and decoded audio checksums in independent FFmpeg runs. F9 compares local and online values with a draggable divider, scrollable tracks and opt-in field selection. [Online lookup and artwork](GUIDE.md#online-lookup-and-artwork).

## Workflow update in 1.4.1

The toolbar includes playback, Convert and ReplayGain. Choose checked tracks, a focused file or the loaded folder, with adjustable parallel processing. F9 now applies specific tags and covers in one window. Album Audit can fetch artwork and embed it directly. See [the guide](GUIDE.md#playback-and-batch-scope).

## Album audit and artwork in 1.4

Open Tools → Album audit and artwork to find track gaps, inconsistent tags and missing or mismatched covers. Filter tracks, export a CSV report and preview artwork fixes for one album. [Read the guide](GUIDE.md#album-audit-and-artwork).

## Portable libraries and ReplayGain in 1.3

Save conversion profiles, organize copies with masks, recheck existing tracks and write relative M3U8 playlists. Tools → ReplayGain measures track and album loudness for MP3 and FLAC. [Instructions and limitations](GUIDE.md#portable-exports-and-replaygain).

## Identify recordings and releases in 1.2

**F10** opens fingerprint identification for checked files. Local matching uses unchecked, titled tracks already in the library. **F9** adds barcode lookup, release ranking by track count and timings, and Discogs release and master searches. See [the guide](GUIDE.md#identify-tracks-with-f10).

| Mode | Requirements |
|---|---|
| F10 local | FFmpeg with the Chromaprint muxer. Check with `ffmpeg -muxers 2>/dev/null \| grep chromaprint` |
| F10 online | Chromaprint, curl, an [AcoustID application key](https://acoustid.org/new-application) and explicit per-search consent |
| F9 MusicBrainz and iTunes | curl, no personal key |
| F9 Discogs | curl and a [Discogs personal token](https://www.discogs.com/settings/developers) |

Enter credentials in the masked fields. They are not saved in preferences. Advanced users can provide GROOVETAG_ACOUSTID_KEY and GROOVETAG_DISCOGS_TOKEN in the process environment. Use your own credentials according to each service’s terms. Keep them out of issue reports. AcoustID and Discogs parsing were tested using fixture responses. Live authenticated service behavior still needs validation.

## Archive protection in 1.1

Open **Tools → Archive protection**. Scan your top-level folder, review the results and explicitly save a baseline. Compare later to find missing, moved, unreadable or changed tracks. Compare duplicate pairs with local playback. See the [archive guide](GUIDE.md#archive-protection) for scope and exclusions.

### Scheduled verification

Once a baseline exists, use a terminal, cron or a systemd timer to run the command below. Pick a new report filename for each run.

    ./GrooveTag-1.5.0-rc.1-x86_64.AppImage --verify-archive "$HOME/Music" > "verification-$(date +%s).csv"

An optional final argument selects another baseline path, absolute or relative to the library root. This mode runs without a desktop, network checks or automatic updates. It never writes a baseline. It outputs a CSV to standard output and does not enable fuzzy matching. No timer is installed by GrooveTag.

| Exit code | Meaning |
|---|---|
| 0 | No baseline changes or errors. Existing duplicate groups can still appear. |
| 1 | Review detected changes, including intentional tag edits. |
| 2 | Verification could not complete or files were unreadable. Check the error stream and any CSV findings. |

A baseline records the root path, UTC Unix timestamp, relative paths, whole-file SHA-256, decoded signed 32-bit PCM SHA-256, sample count per channel, sample rate, channels, codec, size and artwork presence. Its checksum detects accidental damage. It is not a digital signature. Keep a trusted copy on independent storage. The first scan cannot establish that a file was already correct when archived. Supported files with multiple audio streams or non-artwork video are reported as unreadable. Only UTF-8 paths are supported.

## Running

**Tag and artwork writes require ffmpeg and ffprobe on PATH.** Install the FFmpeg package using your Linux distribution's package manager, for example `sudo apt install ffmpeg` on Ubuntu or Debian. The AppImage uses these programs locally for every tag edit. Browsing and filename-only moves work without them.

This early release writes to your music files. Start with copies and review the preview before saving.

Download the x86-64 AppImage and its matching SHA-256 file from [GitHub Releases](https://github.com/Bolkarr/GrooveTag/releases). Open a terminal in the download folder and run

    sha256sum -c GrooveTag-1.5.0-rc.1-x86_64.AppImage.sha256
    chmod +x GrooveTag-1.5.0-rc.1-x86_64.AppImage
    ./GrooveTag-1.5.0-rc.1-x86_64.AppImage "$HOME/Music"

On systems without FUSE use

    ./GrooveTag-1.5.0-rc.1-x86_64.AppImage --appimage-extract-and-run "$HOME/Music"

The release targets x86-64 Linux with glibc 2.31 or newer, libgcc, a desktop session with OpenGL, and system X11 or Wayland libraries. Install curl for online lookups. No Rust or Python installation is required to run the AppImage. The development builds under Actions use the runner's system libraries and may have different requirements.

To build from source, use current stable Rust and Cargo, a C linker, and standard Linux desktop libraries. On Ubuntu or Debian typical prerequisites are build-essential, pkg-config, libxkbcommon-dev, libwayland-dev, libx11-dev, libgl1-mesa-dev and curl. Then run:

    git clone https://github.com/Bolkarr/GrooveTag.git
    cd GrooveTag
    git switch --detach v1.5.0-rc.1
    cargo build --release --locked
    ./target/release/groovetag "$HOME/Music"

To package a local build, install libxkbcommon-x11-0 and squashfs-tools with zstd support and run `packaging/appimage.sh` from the repository root. It checks the AppImage runtime against a pinned digest before packaging. If the upstream continuous asset changes, supply a matching local file via `APPIMAGE_RUNTIME` or review the upstream release and update the digest. The AppImage and checksum appear in `dist/`. The output inherits the build host’s glibc requirements.

## File tag editor

![Editor with embedded cover](Editor.png)

Open one file with F5 or a double-click. For an album, check the tracks and use Ctrl+F4 → Edit All Supported Tag Fields. The General, Lyrics, Additional, More Additional and Sorting pages follow the reference layout. ID3v2.4 adds dates, credits, original recording data and web links. Hover over a field for its MP3 identifier. Only checked fields are written. Active numbering, trim and swap settings still apply.

Drop a JPEG or PNG (up to 12 MB), enter an image path and press Add, or choose Folder art. Apply embeds the image in every checked track. Keep original cancels the queued cover change. Remove clears the front cover. Save to file exports to a new path. The file pane follows the focused track after saving.

Apply skips the review dialog and still validates, backs up and checks each write. Hidden checked files require Preview changes. Back leaves edits staged. Reset edits discards them.

New MP3 tags use [ID3v2.4](https://id3.org/id3v2.4.0-frames). Existing [v2.3](https://id3.org/id3v2.3.0) tags keep their version. Use four digits for v2.3 years. Some fields use named TXXX extensions, including podcast and video metadata. Other players may not recognize these. The Frames page lists all 83 v2.4 frame types and shows the actual MP3 frame IDs. Specialized data such as encryption, timing events and synchronized lyrics are read-only. Rating uses 0–255. Use 1 or 0 for compilation and podcast flags. Credits use `role=name` pairs separated by a semicolon and a space.

All 77 editor fields have round-trip tests on generated MP3 and FLAC files. Other containers support subsets. Unsupported or unverifiable changes stop the batch. Numeric formats may normalize padding. Check your player with sample copies first.

Drag the blue title bars to position Tag Editor, Mask Editor, Preview and Undo inside the main window. Save and Previous / Save and Next follow the current filtered list, saving changes before moving. Cancel offers to discard pending edits. Back leaves them staged.

## Online lyrics and karaoke

1. Open one song with F5. Choose Lyrics and check the artist and title in the search box.
2. Choose Find lyrics. GrooveTag sends the search text to [LRCLIB](https://lrclib.net/docs). Audio stays local. Compare the artist, album and duration in the match list. A different mix may have different timing.
3. Use lyrics stages plain text. Apply writes it into the audio tag. Check Write lyrics to edit text manually.
4. For a result marked LRC, Save timed .lrc creates a separate UTF-8 file immediately beside the song. For example, `01 - Song.flac` gets `01 - Song.lrc`. Existing files are never overwritten. Play with a compatible player. If you rename the song, rename the LRC to match.

Timed export is independent of Apply and Undo. Search is optional and requires curl. Availability and rights vary by song. Use lyrics you have permission to use.

## First album

Start with a copy of an album. Type or drop a folder, open a subfolder on the left, or click Up. The file list includes nested folders automatically. Changing folders or refreshing clears edits. Wait for the scan to finish or cancel it from the status bar. A cancelled scan keeps the previous list.

* Click a row to inspect artwork. Check boxes or Ctrl-click to select tracks. Shift-click selects a range and Ctrl+Shift-click adds a range. Double-click or press F5 to edit one track. Back returns to the batch editor with changes staged. Reset edits before switching that edit to another selection.
* Click the checkbox to the left of File name to select every listed track, including rows below the viewport. Click again to clear those tracks. A dash indicates a partial selection. Hidden tracks retain their selection. Invert toggles visible tracks. Filtering and Hide checked keep hidden tracks in the batch. Show all reveals them. Check the warning in Preview before saving.
* Click a column heading to sort. Shift-click another to add a sort key. Click a header divider once to fit the column on its left to every matching row, including those offscreen. Drag to set a manual width. Columns controls order and visibility. Right-click a row to change its position for numbering or online matching.
* Use F8 to collapse the tools. View restores closed covers. Options has compact rows, light mode and hidden folders. On normal exit the app saves layout, recent paths and favorites locally in `$XDG_CONFIG_HOME/groovetag/browser.json` (usually `~/.config/groovetag/browser.json`).

* F4 renames selected files. Try `%1 - %2` or `%aa/%3/%6 - %2`. A single name stays beside the original. A multi-part mask creates folders relative to the open folder and moves selected files into them. Nonmusic files and old directories stay put. Extensions are automatic.
* Ctrl+F4 edits tags. Check a field to enable editing. Unchecked fields are gray and show shared values or “Mixed values”. Unchecked fields keep their values. A checked blank removes a field. Trim all, Swap and Auto track are separate operations. Copy from Focused File loads values unchecked. Use Edit All Supported Tag Fields to choose which ones to apply. Auto numbering follows list order. Reset edits before switching from a single-track edit to a batch if you do not want to copy its values.
* Mask Editor can save named profiles. The mask dropdown keeps separate rename and import histories. Try `%f/{albumartist|Various Artists}/%3/Disc %#/%6 - %2` for a format directory and fallback album artist. Auto track supports a starting number, increment, digit count and resets per folder or disc.
* Shift+F4 reads the end of a path without the extension. Try `%1/%3/%6 - %2` for Artist/Album/02 - Title.flac. Choose unambiguous separators. Use Mask Editor to insert variables. Try `%d - %1 - %2` to skip a prefix, `%cp` for composer and `%co` for conductor. Filename, sequence, bitrate and duration are ignored on import.
* F9 opens a separate, resizable search window with artist, album and year from your selection. Search MusicBrainz, iTunes or Discogs. Clear the year to include reissues. Load tracks for one or all results. Get downloads artwork and View enlarges it. Select a track to compare the current and online tags. All fields start unchecked. Use All tags for the 11 import fields and Embed cover independently. Review changes and Apply changes stay in the search window. Cancel discards the search without changing queued edits. Sort by disc / track first if possible. The first selected row receives the first unskipped track by default. Track controls let you compare durations, adjust titles, change track order, match by disc and track number, choose which fields to import or fill empty fields only. Select an online edition manually and review differences before writing. Review every title, especially where filename sorting puts 10 before 2. Excess selected files block the preview. Release-group artwork may differ from your pressing.
* Drop a JPEG or PNG onto Folder art to preview it, then Save to create a new image file or Embed to queue it for checked tracks. Dropping an image elsewhere immediately queues it for embedding. Use Reset to discard it. Artwork tools also imports folder.jpg or exports to folder.jpg or folder.png without overwriting. A queued cover applies across tabs until reset. MP4 stores untyped artwork, so the first image is treated as the front cover.
* Preview, Rename, Save Tags and Write Tags open a review showing each path and changed value. Apply changes writes verified copies. Undo restores the latest batch even after a normal exit and restart. The settings file records paths and file stamps for the latest batch. Keep the backup files in place.

## Verification on every save

1. GrooveTag copies the original to a unique backup and checks the complete file against the source using SHA-256.
2. It edits a separate copy, reopens the saved tags and checks the expected fields and front cover.
3. FFprobe compares audio properties. FFmpeg reads every audio stream from the backup and staged copy. GrooveTag compares SHA-256 hashes of both encoded packets and fully decoded 64-bit PCM samples. Artwork is excluded from the audio hashes. Unreadable or mismatched audio blocks replacement.
4. On Linux, in-place edits prefer atomic file exchange. When exchange is unsupported, GrooveTag verifies an extra rollback copy before attempting a replacing rename. Allow space for that additional copy. The original stays available until a fresh read of the installed file matches the verified copy's whole-file SHA-256. A failed check triggers rollback. Filename-only moves and Undo verify whole-file bytes. These operations require compatible local filesystems.
5. Batch progress counts verified files. Stop after current file lets the active write finish. A failure stops the batch. Undo covers the successfully saved files.

Audio checks take time, particularly on long tracks. They detect differences and decoder errors but cannot guarantee the original recording was undamaged, preserve every proprietary metadata field or protect against later disk failures. Keep an independent backup.

## Archive safety and limits

Each modified file is copied into its own unique directory under .groovetag-backups in the open folder with its relative path preserved. Keep a separate backup. Allow enough space for all originals and a staging copy. For manual recovery, move the edited file aside and copy its backup back to the original path. A batch stops at the first failure. Earlier changes remain. Avoid concurrent writes and use trusted folders on a local filesystem with hard links. Ownership, permissions, timestamps, tag revisions and format-specific fields can change. Multiple values show the first value and editing replaces that field. Linked files and hidden subdirectories are skipped. Recursive scans run in the background. Folder tree expansion, reading a focused cover and direct single-track saves can still block the window. For large archives work album by album.

See the [format test matrix](#format-test-matrix) for tested containers and exclusions.

Search sends the query to the chosen service. Tag and image requests use release IDs or artwork URLs. Music files stay local. MusicBrainz requests use the Cover Art Archive for images. Service availability, catalog data, terms and artwork rights vary. Only download and use artwork you have permission to use.

## Tests

Install FFmpeg with libspeex for local tests. The second command also queries live catalogs and can fail during throttling or outages.

    cargo test --locked
    cargo test --locked live -- --ignored --nocapture

## Development priorities

See the [roadmap and feature inventory](ROADMAP.md), [milestone checklist](TODO.md) and [GitHub milestones](https://github.com/Bolkarr/GrooveTag/milestones).

- Test the browser on large libraries and slow network mounts.
- Improve track matching for multi-disc albums and partial selections.
- Expand format tests and investigate safe WMA support.

See [Contributing](CONTRIBUTING.md) for the project layout and test process. Use GitHub Issues to report bugs or propose improvements.

## License

GrooveTag is free software under the [GNU General Public License](LICENSE), version 3 or any later version. Album artwork and catalog data remain subject to their respective terms.

## Archive tools (0.8)

Check the tracks you want and open Tools → Archive tools. Choose a new output filename relative to the current folder or enter an absolute path. CSV uses exact paths in the first column and accepts a subset of exported field names. An empty cell clears that field. JSON backs up the displayed tag values only. Neither format captures artwork or opaque frames. Open CSV as plain text to avoid formula interpretation by spreadsheets.

Choose a field and enter rules on separate lines, for example `spaces`, `re: +- +=> — ` and `title`. Review before applying. Rules can be saved as text. Replacements can compound on repeated runs. Audit groups tracks by folder and disc and flags potential duplicates by artist, title and duration.

After an interrupted tag-only save, refresh the folder, check the affected tracks, choose History and select the journal by timestamp. Resume previews pending changes. Restore journal previews the previous values. Conflicting tags block recovery. Verify file identities before applying, especially if you replaced files at the same path. Journals record planned changes and can contain private metadata. Removing a journal leaves all full audio backups intact. For moves and artwork use the original backups.

## Playback and playlists (0.9)

Open Playlist → Playback and playlists. Play focused or checked tracks using FFplay, or open the focused track in the desktop default player with xdg-open. Play buttons also appear in the single-file editor and matching dialog. Stop in the Playlist menu. Playback needs ffplay on PATH.

Queue checked tracks in list order and enter a new .m3u8 or .m3u filename. Both use UTF-8 and absolute paths. Load / remap reads local playlists relative to the playlist folder. Scan all referenced files first. Missing paths from the most recent rename resolve through Undo while that history is available. Reload the original playlist after renaming, review the queue, then save to a new name. Repeats are kept. Comments and custom directives are omitted.

Tools → Format inspector and ID3 shows MP3 versions for checked files and lists excluded formats in the current directory. Conversion requires explicit consent and a review. Check the backup before deleting anything. ID3v2.2 needs explicit conversion. Fill missing from ID3v1 copies common fields into v2 without overwriting populated values. It does not synchronize edits back to v1.

## Format test matrix

Generated fixtures in src/tests.rs and src/media.rs. All writes check the staged audio and installed file. Passing a fixture does not guarantee support for every file variant.

| Container / codec | Read | Tag write | Cover | Preservation checked |
|---|---|---|---|---|
| MP3 | Yes | v2.3 and v2.4 | Embed | Unicode, VBR conversion, ratings, multiple artists, undo |
| MP3 legacy | v1 and v2.2 detection | No legacy output | Untested | Explicit upgrade required for v2.2 |
| FLAC | Yes | Yes | Embed | 77 fields, undo |
| M4A / ALAC | Yes | Title | Embed | Cover retained during second edit |
| MP4 / AAC | Yes | Title | Embed | Cover retained during second edit |
| M4A / AAC | Yes | Common fields | Embed | Undo |
| Ogg Vorbis, Opus, Speex | Yes | Common fields | Embed | Undo |
| WAV, AIFF, WavPack | Yes | Common fields | Embed | Undo |
| APE, Musepack, raw AAC | Best effort | Untested | Untested | No fixture coverage |
| WMA, ASF, WMV, DSF, M4P, True Audio, OptimFROG | Excluded by extension | Disabled | Disabled | No writes |

Run the playlist test with TEST_FFPLAY=1 and SDL_AUDIODRIVER=dummy to exercise actual queue advancement without speakers. Format exclusion is extension-based and cannot identify all DRM variants.

## 1.0 release candidate

The AppImage is the primary Linux download. Experimental Debian and RPM packages install the executable, guide, icon and desktop entry. Verify the corresponding .sha256 file first. Use sudo apt install ./GrooveTag-1.5.0-rc.1-x86_64.deb or sudo dnf install ./GrooveTag-1.5.0-rc.1-x86_64.rpm on the respective distribution. Remove with sudo apt remove groovetag or sudo dnf remove groovetag. On RPM systems install a distribution-compatible FFmpeg build with the codecs you need.

The native package smoke test uses isolated package roots without dependency resolution. Clean desktop distribution testing and Flatpak remain open. The new free-space check estimates backups, temporary files and growth before a batch and again before each write. Other processes, quotas, filesystem overhead and unusually large metadata can still exhaust storage. The estimate does not reserve space.

To repeat the generated scan and restore test run GROOVETAG_SCAN_COUNT=10000 cargo test --locked release_scan_and_restart -- --nocapture. The benchmark covers scanning short FLAC fixtures and excludes rendering, network requests and fixture creation.

## Updates and conversion

Download this AppImage manually if using 1.0 RC 1 or earlier to enable AppImage self-updates. Help provides startup and manual controls. The updater checks the public GitHub releases API over HTTPS, filters by semantic version and release channel, and verifies the x86_64 AppImage against GitHub’s SHA-256 asset digest before replacing it atomically. This trusts the GitHub repository and release infrastructure. There is no independent signing key. No music paths or tags are sent by the updater. Read-only, symlinked and multiply linked AppImages cannot be replaced automatically.

Tools → Convert lossless files uses FFmpeg and FFprobe. Choose MP3 CBR 320, 256 or 192 kbps, MP3 V0 or V2, FLAC, ALAC or WAV. Lossless output requires matching decoded PCM hashes, channel count and sample rate. MP3 must match a fresh encode at the selected preset by audio packet SHA-256, pass full decoding and match expected duration, sample rate and channel count. Save verification report exports the results. The converter hashes the source before and after conversion and publishes new files without overwriting existing ones. Output storage must support hard links. See [the guide](GUIDE.md) for limits and recovery instructions.

See the [feature comparison and ranked proposals](FEATURE-REVIEW.md) for the next milestones.
