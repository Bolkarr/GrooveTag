# GrooveTag feature review

The main goal is to make a large archive safe to maintain while keeping familiar file lists, keyboard shortcuts and previews. This is a review of published features and the supplied Tag&Rename screenshots. It does not benchmark competing programs or cover every product.

## Recommended work

| Priority | Proposed workflow | How to tell it works |
|---|---|---|
| 1 | **Verify archive** from Tools. Save a local manifest of paths, file hashes, audio hashes, sample counts and last verification dates. | A tag-only edit differs from changed audio. Missing, unreadable, moved and new files are separate results. A rescan never replaces the trusted baseline automatically. |
| 2 | **Review duplicates** by file hash, decoded sample identity and optional fingerprint similarity. Compare format, mastering, tags, cover, path and playlists side by side. | A FLAC and its MP3 derivative appear as related recordings. Distinct live takes stay separate until reviewed. Nothing is deleted automatically. |
| 3 | **Identify an unknown album** with local Chromaprint and optional AcoustID. Show duration, country, catalog number and match confidence in the existing F9 window. | Local-only mode sends nothing. An online request requires opt-in. Ambiguous editions require manual selection and preview. |
| 4 | **Make portable copies** with named conversion profiles for car, phone and home. Include folder masks, artwork limits, playlists and incremental export. | One FLAC library can feed both V0 and 320 kbps folders. A rerun skips verified outputs, reports conflicts and never deletes unrelated files. |
| 5 | **Album quality report** for missing art, inconsistent disc totals, low-resolution images, mixed years, missing credits, artwork differences and possible encoding errors. | Each warning filters the main list. Corrections use existing review and undo. |
| 6 | **ReplayGain** analysis with track and album loudness, peak values and tag-only writes. | A quiet introduction stays quiet relative to the album. Audio fingerprints and decoded audio checksums stay unchanged. |
| 7 | **Spreadsheet editing** with paste across rows, split and merge multi-value tags, keyboard fill-down and saved cleanup chains. | Pasting into filtered rows previews the exact target paths and leaves hidden rows alone. |
| 8 | **Karaoke and classical tools** with synchronized LRC editing, playback offset correction, work, movement, performers and conductor roles. | LRC round trips preserve timestamps and Unicode. Different recordings of the same work keep separate performer credits. |
| 9 | **CUE and disc images** with gap-aware splitting and optional external rip verification. | Track boundaries match the cue sheet. Report database absence separately from a confirmed mismatch. |
| 10 | **Automation** with a dry-run CLI, saved searches, rule-based playlists and watched folders that queue proposals. | GUI and CLI previews agree. Folder monitoring never edits a file still being copied. |

## Products and sources

| Reference | Relevant feature | What to adapt |
|---|---|---|
| Tag&Rename, supplied screenshots | Mask editor, file and folder art, album matching | Keep new workflows in separate dialogs with a shared preview. |
| [Mp3tag](https://docs.mp3tag.de/actions/) | Merge and remove duplicate fields, export artwork, action groups | Make rule sequences reusable across columns. |
| [puddletag](https://docs.puddletag.net/) | Spreadsheet-like tagging | Add rectangular paste and fill-down. |
| [Kid3](https://kid3.kde.org/) | Synchronized lyrics, event timing, command-line editing | Add timestamp editing with playback and a scriptable preview. |
| [Tagger](https://github.com/NickvisionApps/Tagger) | Synchronized and unsynchronized lyrics | Keep plain lyrics separate from karaoke timestamps. |
| [MusicBrainz Picard](https://picard.musicbrainz.org/) | AcoustID identification and plugins | Match poorly named recordings without relying on filenames. |
| [beets](https://beets.readthedocs.io/en/stable/plugins/index.html) | Duplicate detection, smart playlists and community checksum tools | Separate exact matches from suggestions and keep a checksum baseline. |
| [SongKong](https://www.jthink.net/songkong/) | Automatic matching and duplicate management | Review changes grouped by album before committing. |
| [Jaikoz](https://www.jthink.net/jaikoz/) | Classical metadata and duplicate tools | Match work, recording and performance separately. |
| [bliss](https://www.blisshq.com/) | Library consistency rules | Turn album standards into saved, repeatable reports. |
| [One Tagger](https://onetagger.github.io/) | Fast tagging for mood, energy and genre | Allow configurable shortcuts during playback. |
| [Strawberry](https://www.strawberrymusicplayer.org/) | Multiple artwork and lyrics sources | Show source, resolution and available lyrics type together. |
| [foobar2000](https://www.foobar2000.org/) | ReplayGain and customizable shortcuts | Analyze loudness without rewriting the audio. |
| [MusicBee](https://www.getmusicbee.com/) | Device and playlist synchronization | Export portable libraries with rewritten relative playlists. |
| [MediaMonkey](https://www.mediamonkey.com/windows/) | Device synchronization, duplicate management and organization | Preview incremental updates by destination. |
| [dBpoweramp](https://www.dbpoweramp.com/dmc.htm) | Multi Encoder and ReplayGain | Produce several verified output profiles from one selection. |
| [fre:ac](https://www.freac.org/) | CUE sheets, playlists and command-line conversion | Retain track order and sidecar files across export. |
| [CUETools](https://cue.tools/wiki/CUETools) | AccurateRip and CTDB verification | Add external checks for eligible CD rips. These answer a different question from verifying a conversion against its local source. |

## Conversion safety

[FLAC verification](https://xiph.org/flac/documentation_tools_flac.html) compares decoded samples against the original. GrooveTag applies decoded PCM comparison to all its lossless outputs. MP3 discards information by design. The converter uses [FFmpeg's hash muxer](https://ffmpeg.org/ffmpeg-formats.html#hash) to compare the stored audio packet payloads with a second encode at the selected settings. This is a repeatability check using the same encoder. It cannot prove subjective quality, detect every encoder defect or establish the provenance of the input.

[WavPack](https://www.wavpack.com/) supports hybrid audio with an optional correction file. Keep it outside the converter until the input can be proven lossless. A filename or extension alone is insufficient.
