# GrooveTag 2.8 RC reference

[User guide](GUIDE.md) · [Build instructions](README.md#running) · [Release history](CHANGELOG.md)

## Filename masks

| Tokens | Meaning in order |
|---|---|
| `%1`, `%2`, `%3`, `%4`, `%5` | Artist, title, album, year, genre |
| `%6`, `%#`, `%aa`, `%9`, `%b` | Track, disc, album artist, comment, BPM |
| `%co`, `%cp` | Conductor, composer |
| `%7`, `%8`, `%0`, `%t` | Original stem, sequence, bitrate, duration for renaming |
| `%d` | Discard one segment during import |

Use `%6 - %2` for a numbered title or `{albumartist|Various Artists}/%3/%6 - %2` for a rename with an album artist fallback. On import, `%d - %1 - %2` ignores the first component. Review the expanded paths and matching .lrc sidecars before applying.

## Field inventory

The editor defines these fields. Storage and interoperability depend on the format. F9 offers a subset for importing release data.

- Artist, Title, Album, Year, Genre, Track, Disc, Album artist
- Composer, Comment, Lyrics, BPM, Conductor, Orig. artist, Copyright, URL
- Encoded by, Rating, Mood, Compilation, Lyricist, Orig. lyricist, Label, Remixed by
- Radio station, File webpage, Artist webpage, Audio source, Radio webpage, Buy CD, ISRC, Catalog #
- Initial key, Grouping, Subtitle, Release time, Podcast, Podcast category, Podcast description, Podcast ID
- Podcast URL, Music/video kind, Show title, Episode ID, Season number, Episode number, Sort title, Sort artist
- Sort album artist, Sort album, Sort composer, Sort show, Encoding time, Delay (ms), Original release, Tagging time
- File type, Involved people, Language, Length (ms), Musician credits, Media, Original album, Original filename
- Owner, Produced notice, Station owner, Encoder settings, Disc subtitle, Copyright URL, Payment URL, Publisher URL
- Custom notes, Track gain, Track peak, Album gain, Album peak
- Work, Movement, Movement number, Movement total, Soloist

## File tag editor



Open one file with F5 or a double-click. For an album, check the tracks and use Ctrl+F4 → Edit All Supported Tag Fields. The General, Lyrics, Additional, More Additional and Sorting pages follow the reference layout. ID3v2.4 adds dates, credits, original recording data and web links. Hover over a field for its MP3 identifier. Only checked fields are written. Active numbering, trim and swap settings still apply.

Drop a JPEG or PNG (up to 12 MB), enter an image path and press Add, or choose Folder art. Apply embeds the image in every checked track. Keep original cancels the queued cover change. Remove clears the front cover. Save to file exports to a new path. The file pane follows the focused track after saving.

Apply skips the review dialog and still validates, backs up and checks each write. Use Edit → Show All before opening the editor if checked tracks are hidden. Populated common values start checked. Mixed values stay unchecked. Reset edits discards them.

New MP3 tags use [ID3v2.4](https://id3.org/id3v2.4.0-frames). Existing [v2.3](https://id3.org/id3v2.3.0) tags keep their version. Use four digits for v2.3 years. Some fields use named TXXX extensions, including podcast and video metadata. Other players may not recognize these. The Frames page lists all 83 v2.4 frame types and shows the actual MP3 frame IDs. Encryption and event timing frames remain read-only. For synchronized MP3 lyrics, use the dedicated F5 Lyrics action. Rating uses 0–255. Use 1 or 0 for compilation and podcast flags. Credits use `role=name` pairs separated by a semicolon and a space.

All 82 editor fields have round-trip tests on generated MP3 and FLAC files. Other containers support subsets. Unsupported or unverifiable changes stop the batch. Numeric formats may normalize padding. Check your player with sample copies first.

Drag the blue title bars to position Tag Editor, Mask Editor, Preview and Undo inside the main window. Save and Previous / Save and Next follow the current filtered list, saving changes before moving. Close or Escape discards pending edits.

## Verification on every save

1. GrooveTag copies the original to a unique backup and checks the complete file against the source using SHA-256.
2. It edits a separate copy, reopens the saved tags and checks the expected fields and front cover.
3. For MP3 and FLAC, FFprobe also reads back changed artist, title and album values independently. FFprobe compares audio properties. FFmpeg reads every audio stream from the backup and staged copy. GrooveTag compares SHA-256 hashes of both encoded packets and fully decoded 64-bit PCM samples. Artwork is excluded from the audio hashes. Unreadable or mismatched audio blocks replacement.
4. On Linux, in-place edits prefer atomic file exchange. When exchange is unsupported, GrooveTag verifies an extra rollback copy before attempting a replacing rename. Allow space for that additional copy. The original stays available until a fresh read of the installed file matches the verified copy's whole-file SHA-256. A failed check triggers rollback. Filename-only moves and Undo verify whole-file bytes. These operations require compatible local filesystems.

5. Stopping prevents further jobs. Active workers may finish. See [recovery](GUIDE.md#recovery) for the difference between manual saves and automatic cleanup.

Audio checks take time, particularly on long tracks. They detect differences and decoder errors but cannot guarantee the original recording was undamaged, preserve every proprietary metadata field or protect against later disk failures. Keep an independent backup.

## Folder navigation

The lower-left folder tree now starts at the Linux filesystem root (/). Use + and − to browse drives and folders without scanning music. Click a folder name to load it in Address and the main file list.

Up opens the parent with its immediate folders and audio files. Use Load all subfolders to include nested albums from that view. System roots such as / and /mnt stay in direct browsing mode. Opening an ordinary music folder still loads its nested tracks for batch editing.

## Archive safety and limits

Each modified file is copied into its own unique directory under .groovetag-backups in the open folder with its relative path preserved. Keep a separate backup. Allow enough space for all originals and a staging copy. For manual recovery, move the edited file aside and copy its backup back to the original path. A failure stops new work. Active writes can finish. Earlier changes remain unless optional rollback succeeds. Avoid concurrent writes and use trusted folders on a local filesystem with hard links. Ownership, permissions, timestamps, tag revisions and format-specific fields can change. Multiple values show the first value and editing replaces that field. Linked files and hidden subdirectories are skipped. Recursive scans run in the background. Folder tree expansion, reading a focused cover and direct single-track saves can still block the window. For large archives work album by album.

See the [format test matrix](#format-test-matrix) for tested containers and exclusions.

Combined queries iTunes, MusicBrainz and optionally authenticated Discogs. A single provider receives the query when selected individually. A shared in-memory cache holds up to 48 successful metadata pages or track lists for reuse within ten minutes. Clear search cache removes cached responses. Artwork is separate. Discogs entries use a credential-specific digest key. Tag and image requests use release IDs or artwork URLs. Music files stay local. MusicBrainz requests use the Cover Art Archive for images. Service availability, catalog data, terms and artwork rights vary. Only download and use artwork you have permission to use.

## Archive tools

Check the tracks you want and open Tools → Archive tools. Choose a new output filename relative to the current folder or enter an absolute path. CSV uses exact paths in the first column and accepts a subset of exported field names. An empty cell clears that field. JSON backs up the displayed tag values only. Neither format captures artwork or opaque frames. Open CSV as plain text to avoid formula interpretation by spreadsheets.

Choose a field and enter rules on separate lines, for example `spaces`, `re: +- +=> — ` and `title`. Review before applying. Rules can be saved as text. Replacements can compound on repeated runs. Audit groups tracks by folder and disc and flags potential duplicates by artist, title and duration.

After an interrupted tag-only save, refresh the folder, check the affected tracks, choose History and select the journal by timestamp. Resume previews pending changes. Restore journal previews the previous values. Conflicting tags block recovery. Verify file identities before applying, especially if you replaced files at the same path. Journals record planned changes and can contain private metadata. Removing a journal leaves all full audio backups intact. For moves and artwork use retained originals if available. Successful F9 and To files writes remove their own backups.

## Playback and playlists

Open Playlist → Playback and playlists. Play focused or checked tracks using FFplay, or open the focused track in the desktop default player with xdg-open. Play buttons also appear in the single-file editor and matching dialog. Stop in the Playlist menu. Playback needs ffplay on PATH.

Queue checked tracks in list order and enter a new .m3u8 or .m3u filename. Both use UTF-8. See the guide for relative paths in portable exports. Load / remap reads local playlists relative to the playlist folder. Scan all referenced files first. Missing paths from the most recent rename resolve through Undo while that history is available. Reload the original playlist after renaming, review the queue, then save to a new name. Repeats are kept. Comments and custom directives are omitted.

Tools → Format inspector and ID3 shows MP3 versions for checked files and lists excluded formats in the current directory. Conversion requires explicit consent and a review. Check the backup before deleting anything. ID3v2.2 needs explicit conversion. Fill missing from ID3v1 copies common fields into v2 without overwriting populated values. It does not synchronize edits back to v1.

## Format test matrix

Generated fixtures in src/tests.rs and src/media.rs. All writes check the staged audio and installed file. Passing a fixture does not guarantee support for every file variant.

| Container / codec | Read | Tag write | Cover | Preservation checked |
|---|---|---|---|---|
| MP3 | Yes | v2.3 and v2.4 | Embed | Unicode, VBR conversion, ratings, multiple artists, undo |
| MP3 legacy | v1 and v2.2 detection | No legacy output | Untested | Explicit upgrade required for v2.2 |
| FLAC | Yes | Yes | Embed | 82 fields, undo |
| M4A / ALAC | Yes | Title | Embed | Cover retained during second edit |
| MP4 / AAC | Yes | Title | Embed | Cover retained during second edit |
| M4A / AAC | Yes | Common fields | Embed | Undo |
| Ogg Vorbis, Opus, Speex | Yes | Common fields | Embed | Undo |
| WAV, AIFF, WavPack | Yes | Common fields | Embed | Undo |
| APE, Musepack, raw AAC | Best effort | Untested | Untested | No fixture coverage |
| WMA, ASF, WMV, DSF, M4P, True Audio, OptimFROG | Excluded by extension | Disabled | Disabled | No writes |

Run the playlist test with TEST_FFPLAY=1 and SDL_AUDIODRIVER=dummy to exercise actual queue advancement without speakers. Format exclusion is extension-based and cannot identify all DRM variants.

## Scheduled verification

Once a baseline exists, use a terminal, cron or a systemd timer to run the command below. Pick a new report filename for each run.

    ./GrooveTag-2.8.4-rc.1-x86_64.AppImage --verify-archive "$HOME/Music" > "verification-$(date +%s).csv"

An optional final argument selects another baseline path, absolute or relative to the library root. This mode runs without a desktop, network checks or automatic updates. It never writes a baseline. It outputs a CSV to standard output and does not enable fuzzy matching. No timer is installed by GrooveTag.

| Exit code | Meaning |
|---|---|
| 0 | No baseline changes or errors. Existing duplicate groups can still appear. |
| 1 | Review detected changes, including intentional tag edits. |
| 2 | Verification could not complete or files were unreadable. Check the error stream and any CSV findings. |

A baseline records the root path, UTC Unix timestamp, relative paths, whole-file SHA-256, decoded signed 32-bit PCM SHA-256, sample count per channel, sample rate, channels, codec, size and artwork presence. Its checksum detects accidental damage. It is not a digital signature. Keep a trusted copy on independent storage. The first scan cannot establish that a file was already correct when archived. Supported files with multiple audio streams or non-artwork video are reported as unreadable. Only UTF-8 paths are supported.

## Native packages

The AppImage is the primary Linux download. Experimental Debian and RPM packages install the executable, guide, icon and desktop entry. Verify the corresponding .sha256 file first. Use sudo apt install ./GrooveTag-2.8.4-rc.1-x86_64.deb or sudo dnf install ./GrooveTag-2.8.4-rc.1-x86_64.rpm on the respective distribution. Remove with sudo apt remove groovetag or sudo dnf remove groovetag. On RPM systems install a distribution-compatible FFmpeg build with the codecs you need.

The native package smoke test uses isolated package roots without dependency resolution. Clean desktop distribution testing and Flatpak remain open. The new free-space check estimates backups, temporary files and growth before a batch and again before each write. Other processes, quotas, filesystem overhead and unusually large metadata can still exhaust storage. The estimate does not reserve space.

To repeat the generated scan and restore test run GROOVETAG_SCAN_COUNT=10000 cargo test --locked release_scan_and_restart -- --nocapture. The benchmark covers scanning short FLAC fixtures and excludes rendering, network requests and fixture creation.


## Export recovery and verification

The saved plan at `$XDG_CONFIG_HOME/groovetag/exports-v1.json` defaults to `~/.config/groovetag/exports-v1.json`. It includes absolute source and destination paths, file identity and settings. Restore checks inode, size and change time. Reuse requires fresh audio verification and selected metadata checks. A portable cover is compared against the resized source image. ReplayGain is measured again on reuse. Saved plans are limited to 32 MiB.

CUE positions are multiples of 1/75 second. The decoder streams signed 32-bit PCM into successive track ranges. GrooveTag checks each output against the corresponding sample count, rate, channels and SHA-256. Early EOF, extra data or a changed source prevents publication. Linux no-replace rename publishes the complete folder.

## Archive analysis methods

Archive protection hashes the entire decoded stream. An optional spectral check observes the same bytes without a second decode. It applies a 1024-sample Hann window every half second to channel one. After at least ten nonquiet windows, energy above 16 kHz below one millionth of total non-DC energy triggers an advisory. For rates of 88.2 kHz or higher, the scanner first checks whether the fraction at or above 22.05 kHz is below 0.00000001. This check also requires ten nonquiet windows. Three consecutive samples at or beyond 99.997% of full scale with the same sign flag a window for possible clipping. The plot keeps up to 128 time columns of 32 frequency bands. Baseline schema and CLI exit codes are unchanged.

With Spectra enabled, the desktop scanner tries a hardware Vulkan adapter unless CPU only is selected. It processes up to 64 windows per batch and compares the first transform with the CPU. Invalid output, disagreement beyond tolerance or a detected Vulkan error switches the scan to CPU. The plot and fingerprints stay out of saved baselines. Audio hashes are independent of this analysis.

Duplicate review compares fingerprints from the first 90 seconds within three whole-second duration buckets on either side. It accepts up to three differing bits per frame on average and rejects flat fingerprints. Shifts of five to 24 frames require at least 128 overlapping frames. A codec hint cannot determine the best master.

Album audit uses the mean absolute horizontal and vertical contrast of a 96×96 grayscale thumbnail. Scores below three flag low detail. Side lengths differing by more than 20% of the longer side flag a non-square image. Among similar brightness patterns, candidate ranking favors sufficient detail, then the longer minimum dimension, then higher contrast.

Disc verification requires a single contiguous audio disc starting at sector zero. GrooveTag streams interleaved stereo PCM, checks each decoded length against the FLAC header and checks file stamps before and after reading. It compares AccurateRip v1 and v2 checksums separately at offset zero. CTDB uses a 5880-frame stride, excluding the first stride and the final stride plus remainder. Database requests contain layout data only. Checksums are computed locally. No parity repair or offset search is performed.
