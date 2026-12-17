# GrooveTag roadmap

[Full to-do list](TODO.md) · [GitHub milestones](https://github.com/Bolkarr/GrooveTag/milestones) · [Contributing](CONTRIBUTING.md)

The aim is to organize a large Linux music library one album or one carefully selected batch at a time. The baseline below is GrooveTag 0.2.0 at `0384a2f`. The comparison draws on Tag&Rename 3.6.5, 3.9.14 and 3.9.15 interface references. Observed commands describe workflows. Unlabeled icons and unopened menus do not establish exact behavior.

## Release sequence

| Milestone | Focus | Tracker |
|---|---|---|
| [v0.3.0](https://github.com/Bolkarr/GrooveTag/milestone/1) | Library navigation and selection | [#1](https://github.com/Bolkarr/GrooveTag/issues/1) |
| [v0.4.0](https://github.com/Bolkarr/GrooveTag/milestone/2) | Rename and extract tags | [#2](https://github.com/Bolkarr/GrooveTag/issues/2) |
| [v0.5.0](https://github.com/Bolkarr/GrooveTag/milestone/3) | Single-track and batch editing | [#3](https://github.com/Bolkarr/GrooveTag/issues/3) |
| [v0.6.0](https://github.com/Bolkarr/GrooveTag/milestone/4) | Online releases and track matching | [#4](https://github.com/Bolkarr/GrooveTag/issues/4) |
| [v0.7.0](https://github.com/Bolkarr/GrooveTag/milestone/5) | Artwork management | [#5](https://github.com/Bolkarr/GrooveTag/issues/5) |
| [v0.8.0](https://github.com/Bolkarr/GrooveTag/milestone/6) | Archive tools and automation | [#6](https://github.com/Bolkarr/GrooveTag/issues/6) |
| [v0.9.0](https://github.com/Bolkarr/GrooveTag/milestone/7) | Format compatibility and playback | [#7](https://github.com/Bolkarr/GrooveTag/issues/7) |
| [v1.0.0](https://github.com/Bolkarr/GrooveTag/milestone/8) | Stable Linux distribution | [#8](https://github.com/Bolkarr/GrooveTag/issues/8) |
| [v1.1.0](https://github.com/Bolkarr/GrooveTag/milestone/9) | Archive protection and local identification | [#9](https://github.com/Bolkarr/GrooveTag/issues/9) |

Priorities reflect the risk of applying an edit to the wrong track. Reliable selection comes before advanced editing. Track matching and artwork depend on that selection model. Some earlier releases provide UI entry points that become fully functional when playback or format support lands. No dates are committed.

## What works today

| Area | Available in 0.2 | Main gap |
|---|---|---|
| Navigation | Folder path, drag and drop, Up, subfolders, refresh and a resizable sidebar | A persistent tree and responsive scans |
| Table | Alternating rows, file, artist, title, album, year, genre, track, disc, album artist, composer, comment, duration, kbps and cover indicator | Configurable columns, ratings, numeric fractions, VBR, header sorting and file type states |
| Selection | Checkboxes, double-click editing, select visible, clear selection, text filtering, file and disc/track sorts, total and selected counts | Independent focus, range selection, field filters and time/size summaries |
| Rename | Presets and typed masks, simple live preview, case conversion, spaces to underscores, paths from tags and extension preservation | Profiles, capitalization rules, folder operations and conditional masks |
| Import | Parse filenames and trailing folder paths, ignore extensions, preview differences and reject unmatched names | Skip token, normalization, per-row errors and partial batches |
| Editing | Twelve fields, trim, swap artist/title and auto-number from a chosen start. Blank keeps a value and `<clear>` deletes it | Explicit field checkboxes, mixed states, richer metadata and single-track navigation |
| Online | MusicBrainz and iTunes search, selected tag prefill, release selection, track offset, independent tag and cover requests and Cover Art Archive fallback | Live authenticated checks and additional providers |
| Artwork | One preview, local JPEG/PNG loading, image drop followed by Load, front-cover replacement/removal, folder.jpg import and folder.jpg or folder.png export | Two independent panels, size information, multiple pictures and quality rules |
| Recovery | Preview, collision checks, staged writes, full-file backups and last-batch undo during the session | Persistent recovery, progress and cancellation. Earlier successful writes can remain after failure |

## Desktop and keyboard reference

Keep the editable tool area above the address and filter rows. Place an expandable folder tree beside a dense track table. Show folder and embedded covers side by side even if one is empty. Keep selection totals visible while users edit. The toolbar, menus and right-click actions should invoke the same operations.

| Shortcut or action | Intended behavior | Status |
|---|---|---|
| F4 / Ctrl+F4 / Shift+F4 | Rename / batch editor / import from filename | Available |
| F9 | Online lookup | Available in GrooveTag |
| F5 / Ctrl+F5 | Edit focused track / edit checked files | Planned |
| F6 / F7 | Edit file or folder name / rename folder | Planned |
| F8 | Hide or restore tools | Planned |
| Ctrl+Delete | Remove metadata with preview | Planned |
| Ctrl+P / Ctrl+S | Play focused file / play selection | Reference bindings. Reserve Ctrl+S for Save in editors and let users remap conflicts |
| Ctrl+Shift+C / Ctrl+Shift+V | Copy tag / paste to focused file | Planned |
| Ctrl+Alt+V | Paste to all checked files | Planned |
| Move Up / Move Down | Change list order for numbering or matching | Planned |
| Delete menu command | Move files to Trash after confirmation | Proposed Linux behavior. Keep separate from Remove Tags |

### Single-file and batch workflows

The newer single-file view shows the full path, a play control, Copy from ID3v1 Tag, Save and Prev, Save, Cancel, Remove Tag and Save and Next. Keep the file open if a save fails. The technical panel should report audio properties separately from editable tags. For instance, the MPEG copyright bit and a copyright text field are independent. Show joint stereo when available and explain whether CRC protection is indicated.

The quick batch editor targets artist, album, year, genre and comment. The advanced dialog should clearly distinguish a focused file from all checked files. Unchecked fields stay untouched. Clearing a field is a deliberate operation. Include hidden checked files in the preview with an explicit warning. Never infer the album or track total from the folder alone.

## Filename compatibility

| Token | Meaning | Status |
|---|---|---|
| `%1`, `%2`, `%3`, `%4`, `%5` | Artist, title, album, year, genre | Available |
| `%6`, `%#`, `%aa` | Track, disc, album artist | Available |
| `%9`, `%b` | Comment, BPM | Available |
| `%7`, `%8`, `%0`, `%t` | Original stem, sequence, bitrate, duration | Generated during rename and ignored during extraction |
| `%co`, `%cp` | Conductor, composer | Planned aliases. Composer already works as `{composer}` |
| `%d` | Discard a matched part of the input | Planned for import |

Use literal separators. Linux paths use `/` and imported masks can use backslashes. Omit the extension. A single name stays beside the source. A mask with folders is relative to the open root.

| Example | Use |
|---|---|
| `%6 - %2` or `%1 - %2` | Album or singles |
| `%6 - %1 - %2` or `%#.%6 - %2` | Compilation or numbered discs |
| `%1 - %3 - %6 - %2` | Include artist and album in a flat collection |
| `%aa/%3/%6 - %2` or `%aa/%4 - %3/%6 - %2` | Artist tree with optional year in the chosen pattern |
| `%1 - %3 (%4)/%6 - %2` | Album folder with year |
| `%aa/%3/CD %#/%6 - %2` | Multi-disc folders |
| `%aa/%3/%6 - %1 - %2` | Compilation with per-track artist |

## v0.6 file integrity and matching

Every tag save must pass the [per-file verification procedure](README.md#verification-on-every-save). Keep these checks mandatory as new formats and lookup sources are added. Extend tests to cover fault injection during disk writes, multi-stream recordings and preservation of unfamiliar metadata.

The file-list header now selects or clears the listed tracks without changing hidden selections. Match tracks compares local and remote titles and durations and supports explicit disc and track matching. Full provider and matching plans remain in [the task list](TODO.md).

## v0.5 lyrics and karaoke

Alpha 1 adds optional [LRCLIB](https://lrclib.net/docs) lookup for a single track. Compare releases by title, artist, album and duration, preview the match and stage plain lyrics or save synchronized lines as a sibling LRC. Existing LRC files are protected. The editor flags possible timing mismatches.

Future work includes a synchronized scrolling preview, timing offsets, a policy for moving sidecars when songs are renamed, batch matching with per-song review and ID3 SYLT support. Keep remote queries opt-in and retain manual lyrics entry offline.

## Advanced editor field inventory

The five groups below describe intended coverage. Some containers cannot store every field. Show unsupported fields before applying edits and verify each supported mapping by saving and reopening a disposable file.

| Tab | Existing values | Additions |
|---|---|---|
| General | Title, artist, album, year, genre, comment, composer, track, disc, BPM, front artwork | Original artist, copyright, URL, encoded by, rating, mood, compilation flag, track and disc totals |
| Lyrics | Embedded text | Dedicated scrolling editor, load and save text files, clear, remove leading spaces and optional capitalization |
| Additional | Album artist | Conductor, lyricist, original lyricist, label, remixer, radio station, ISRC, catalog number, initial musical key and links for file information, artist, audio source, station and CD purchase |
| More Additional | — | Grouping, subtitle, release time, podcast flag, category, description, ID and URL, music/video kind, show title, episode ID, season and episode numbers |
| Sorting | — | Sort title, artist, album artist, album, composer and show |

Archive extensions proposed for GrooveTag include barcode/UPC/EAN, release country, type, original release date, MusicBrainz recording and release IDs, Discogs release and master IDs, ReplayGain and work/movement credits. Sort tags must preserve the display spelling.

## Online services and format coverage

- Keep MusicBrainz, Cover Art Archive and iTunes. Validate Discogs results for physical editions, labels, masters and catalog numbers.
- Reference controls include Amazon US, UK, Germany, France, Canada and Japan, album-only classical search and TrackType. Treat these and legacy freedb workflows as research. Verify API availability and permitted use before building integrations.
- Potential sources include Deezer for album data, Last.fm for artist and genre information, and AcoustID for fingerprint matching. Review rights and privacy for artwork, reviews, lyrics and fingerprints.
- Generated write, artwork, rename and restore tests cover MP3, FLAC, Ogg Vorbis, Opus, M4A, WAV, AIFF, WavPack and Speex. This does not establish every codec or tag revision in each container.
- Verify ALAC separately from AAC in M4A. Investigate APE, Musepack MPC/MP+, raw AAC, MP4 and M4B. Track APEv1/v2 and ID3 compatibility separately.
- Research WMA including lossless, ASF/WMV, DSF, True Audio and OptimFROG. Detect protected M4P and unsupported media without modifying them.

## Engineering direction

Keep Rust, egui/eframe, Lofty, image and Cargo tests. Separate UI state, batch planning, metadata mappings, filesystem transactions, artwork and provider adapters as they grow. Evaluate TagLib for gaps, reqwest in place of curl, worker threads or Tokio for background tasks, TOML for preferences, SQLite for cache and recovery, rodio/Symphonia for playback and Chromaprint for fingerprints. These are candidates, not new dependencies.

Use generated audio and anonymous examples in tests. Verify that all unrelated metadata and audio survive a write. Exercise a mixed folder with tracks 9/12 and 3/13, a missing cover, a name collision and a failed save before releasing changes to batch workflows.

## v0.7 alpha 1

F9 opens a separate search window. Compare MusicBrainz or iTunes editions by year, label, track count and duration where available. Inspect the tracks and cover before staging changes. The main window retains track matching and verified writes. Album search uses MusicBrainz by default. MusicBrainz artwork comes from the Cover Art Archive.

The artwork milestone remains open for cropping, additional picture types and finding albums with missing or inconsistent covers. See [TODO](TODO.md).

## v0.8 alpha 1

Tools → Archive tools adds action lists, audit, catalog export and previewed tag recovery. See README for journal limitations.

## v0.9 alpha 1

Playback, playlist remapping and ID3 inspection are available. See README for the fixture matrix. Keep excluded formats outside the editor pending preservation tests.

## v1.0.0-rc.1

This candidate adds pre-write storage estimates, cancellation and recovery regressions, an offline guide and native packaging. Stable release remains pending clean desktop testing and the outstanding distribution work in TODO.md.

## v1.0.0-rc.2

AppImage startup updates and conversion of checked lossless tracks are available. An initial manual installation is required. Future work includes independent release signatures, more source codecs and configurable metadata mapping.

## v1.0.0-rc.3

Mandatory conversion verification now includes a second MP3 encode, selected tag and cover checks, installed-file verification and optional report export. See the [comparison and proposed priorities](FEATURE-REVIEW.md) for future milestones.

## v1.1.0-rc.1

Archive protection now includes read-only comparisons, explicit checksum baselines, duplicate review and a scheduler-friendly CLI. Fingerprinting is optional and local. Online identification and extensibility remain separate follow-up work in #9.

| Proposed version | Focus |
|---|---|
| 1.2 | Opt-in AcoustID matching, MusicBrainz and Discogs |
| 1.3 | Conversion profiles, ReplayGain and portable library exports |
| 1.4 | Artwork management and album audits |
| 1.5 | Synchronized lyrics, editing and automation |

## v1.2.0-rc.1

F10 offers local matching and optional AcoustID recording lookup. F9 adds MusicBrainz barcode search, timing-based edition ranking and Discogs releases and masters. Live authenticated provider validation remains open. The next proposed milestone covers conversion profiles, ReplayGain and portable exports.

## v1.3.0-rc.2

Named export profiles, path masks, verified reuse, relative playlists and MP3/FLAC ReplayGain preview. Artwork limits and multi-profile queues remain open. Next milestone covers artwork management and album audits.

## v1.4.0-rc.1

Album and artwork audits, report filters, CSV export, album-scoped cover selection, resizing and verified replacement. Groups are folder-local. The next milestone covers synchronized lyrics, editing and automation.

## v1.4.1-rc.1

Toolbar playback and processing, verified parallel conversions, parallel track gain analysis, single-window online edits, artwork lookup in album audits and corrected AppImage filenames. Synchronized lyrics remain planned for 1.5.

## v1.4.2-rc.1

Independent audio hash checks and opt-in F9 comparison for tags and artwork. Lyrics and automation remain on the 1.5 roadmap.

## v1.4.3-rc.1

Parallel online writes, automatic cleanup after complete verification, artwork comparison, folder artwork transfers and AppImage restart. See the online section of GUIDE.md for backup retention.

## v1.4.4-rc.1

Select entire folder branches in the track list and edit common metadata across a collection. See the collection example in GUIDE.md.

## v1.5.0-rc.1

Timed LRC editing, scrolling playback preview, offsets, reviewed batch searches, rename and Undo support, and JSON Lines cleanup previews. F9 centers on its parent and the AppImage manages rollback retention. Future work includes native ID3 SYLT writing, saved searches and watched-folder proposals.
