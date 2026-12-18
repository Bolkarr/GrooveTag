# GrooveTag feature review

The main goal is to make a large archive safe to maintain while keeping familiar file lists, keyboard shortcuts and previews. This is a review of published features and the supplied Tag&Rename screenshots. It does not benchmark competing programs or cover every product.

## Status in 2.8 RC 1

| Workflow | Available | Opportunity |
|---|---|---|
| Online comparison | Combined search, individual field sources and back cover export | Compare additional artwork types and editions |
| Library performance | SQLite metadata cache, incremental reads, worker controls and thumbnail reuse | Profile large mixed libraries and startup |
| Archive verification | Adaptive parallel scans, PCM and file baselines, read-only CLI reports and zero-offset CD checks | Benchmark large and remote archives |
| Duplicate review | Exact files, identical PCM, shifted Chromaprint comparisons and A/B playback | Show playlist references before resolving duplicates |
| Identification | Local fingerprints and optional AcoustID in F10, edition ranking in F9 | Suggest missing tracks across editions |
| Portable copies | Queued profiles, incremental checks and relative playlists | Test saved queue recovery across mount changes |
| Album audit | Cover ranking, edge detail, aspect ratio, cropping, spelling previews and coverage reports | Compare detailed image differences |
| Spectra | Sampled spectrograms, high-frequency and clipping advisories, Vulkan with CPU fallback | Benchmark physical GPUs and evaluate false positives |
| ReplayGain | MP3 and FLAC track and grouped album analysis | Review group membership before measuring |
| Spreadsheet workflows | CSV exchange and saved cleanup rules | Preview rectangular paste and keyboard fill-down |
| Karaoke and classical | LRC, GrooveTag SYLT, timing shifts and classical credits | Support more languages and external timing formats |
| Disc images | Verified single-FLAC CUE splits | Extend zero-offset FLAC verification to pregaps and other containers |
| Automation | Archive verification, rule previews, saved filters and folder watch | Rule playlists and persistent monitoring |

The [roadmap](ROADMAP.md) prioritizes a subset of these opportunities. See the [checklist](TODO.md) for outstanding release tests.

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
| [CUETools](https://cue.tools/wiki/CUETools) | AccurateRip and CTDB verification | Compare eligible FLAC discs at zero offset. These answer a different question from verifying a conversion against its local source. |

## Conversion safety

[FLAC verification](https://xiph.org/flac/documentation_tools_flac.html) compares decoded samples against the original. GrooveTag applies decoded PCM comparison to all its lossless outputs. MP3 discards information by design. The converter uses [FFmpeg's hash muxer](https://ffmpeg.org/ffmpeg-formats.html#hash) to compare the stored audio packet payloads with a second encode at the selected settings. This is a repeatability check using the same encoder. It cannot prove subjective quality, detect every encoder defect or establish the provenance of the input.

[WavPack](https://www.wavpack.com/) supports hybrid audio with an optional correction file. Keep it outside the converter until the input can be proven lossless. A filename or extension alone is insufficient.
