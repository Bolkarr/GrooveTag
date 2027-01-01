# GrooveTag

A Linux music tag editor and archive manager written in Rust. Browse nested albums, edit checked fields across thousands of tracks, compare online releases, and verify audio before replacing a file.

**2.8.4-rc.1 is a prerelease.** These guides cover the [tagged release source](https://github.com/Bolkarr/GrooveTag/tree/v2.8.4-rc.1). Development and release work now share one branch, `main`. Use the pinned build instructions below to reproduce this release.

[Download AppImage](https://github.com/Bolkarr/GrooveTag/releases/download/v2.8.4-rc.1/GrooveTag-2.8.4-rc.1-x86_64.AppImage) · [SHA-256](https://github.com/Bolkarr/GrooveTag/releases/download/v2.8.4-rc.1/GrooveTag-2.8.4-rc.1-x86_64.AppImage.sha256) · [DEB, RPM and release notes](https://github.com/Bolkarr/GrooveTag/releases/tag/v2.8.4-rc.1)

![Nested music folders with checkboxes for batch editing](docs/GrooveTag-tree.png)

## Changes in 2.8.4

- Places now spans the folder pane and shows Home, Downloads and starred folders. Drag the divider to resize Places. Each pane shows scrollbars only when its content overflows.
- Favorites save immediately to favorites.json in the GrooveTag configuration folder. The first launch imports existing favorites from browser.json, even when other preferences are incompatible.
- Tools, folder art and file art stay visible. Removed the View menu, F8 toggle and artwork hide controls.
- Standardized button text and height throughout the application, including Reset edits and the folder controls.

## Changes in 2.8.3

- Tag and cover batches default to eight parallel files. Choose 1–16 under Options → Parallel tag writes. Renames stay sequential. Backup, audio verification and recovery checks remain enabled.
- The Tag Editor opens with populated shared values checked. Mixed and empty fields stay unchecked. Close discards pending edits. Save and Previous and Save and Next remain available for individual tracks.
- Browse previews a local JPEG or PNG. Apply reviews the cover change for checked tracks. Columns sits beside Open, folder controls share a row, and Find contains search and watch controls.
- Resize the conversion window to see more destinations. Convert and Cancel share a row. Conversion and ReplayGain start with up to eight workers, limited by available CPUs.
- Online batch completion places Close in the lower right.

## Fixes in 2.8.2

- Tag saves now recheck a backup if the filesystem reports a changed file stamp during verification. GrooveTag accepts the new stamp only after a stable reread matches the original SHA-256. Changed bytes, linked backups and unstable files still stop the save.
- MusicBrainz requests retry transient errors up to four times with increasing delays. Persistent HTTP 503 errors now explain what happened and suggest alternatives.
- In F9, click an album track and use Up or Down to compare adjacent songs. The selection scrolls into view. The on-screen arrow buttons still reorder tracks.

The backup fix was tested with a generated FLAC track and a simulated metadata change. Keep existing recovery files until you have checked the originals.

## Folder navigation in 2.8.1

The lower-left folder tree now starts at the Linux filesystem root (/). Use + and − to browse drives and folders without scanning music. Click a folder name to load it in Address and the main file list.

Up opens the parent with its immediate folders and audio files. Use Load all subfolders to include nested albums from that view. System roots such as / and /mnt stay in direct browsing mode. Opening an ordinary music folder still loads its nested tracks for batch editing.

## Archive analysis in 2.8

Upgrade an earlier AppImage using **Help → Check and install update → Restart now** in the AppImage. The restart option appears after installation. Versions 2.4 through 2.7 were development milestones bundled into 2.8 RC 1.

[User guide](GUIDE.md) · [Release checklist](TODO.md) · [Performance tests](PERFORMANCE.md) · [Roadmap](ROADMAP.md)

- 2.4 chooses archive workers using CPU count, available memory and disk type. AVX2-capable x86 CPUs use a specialized fingerprint comparison.
- 2.5 batches spectrum calculations on Vulkan. Each batch starts with a CPU reference check. A detected failure switches the scan to CPU and displays the reason and troubleshooting steps.
- 2.6 adds sampled spectrograms and an advisory for high-rate recordings with little ultrasonic energy.
- 2.7 extends optional Chromaprint matching and adds guidance when comparing two recordings.
- 2.8 flags possible clipping, low-detail artwork and non-square covers, and suggests a cover to inspect among visually similar images.

In Tools → Archive protection enable Spectra and hover over result paths. Select CPU only to skip Vulkan. Integrity hashes and write verification stay on CPU. Findings are advisory. No automatic deletions or cover replacements.

Tested with software Vulkan and a missing driver. Physical GPU performance remains unmeasured.


**Protect your collection.** Archive scans are read-only. A spectral warning alone cannot establish how a recording was encoded. See [CPU fallback and troubleshooting](GUIDE.md#spectra-and-cpu-fallback) and [analysis limits](REFERENCE.md#archive-analysis-methods).

Tools → Album audit and artwork summarizes storage, play time, formats, lyrics and artwork coverage. Review artist spelling suggestions for checked tracks, then approve any edits through the normal verified write process.

Check CD online compares a complete disc of numbered 16-bit stereo 44.1 kHz FLAC tracks against AccurateRip and CTDB. Only disc layout identifiers leave the computer. This first version checks zero offset only. Other pressings, pregaps and drive offsets can prevent a match.

Keep independent backups and review findings before editing.

## Verified exports in 2.2

F9 opens a separate desktop window again. Drag the title bar or resize from the edges. On Wayland the desktop controls initial placement.

Save an export queue, pause between files and restore it after restarting. Restored jobs recheck finished audio and refuse changed sources or conflicting outputs. Save the queue before starting if you want to resume later.

Profiles now remember worker count, track ReplayGain, artwork limits and matching LRC lyrics. Suggest workers samples source read speed. Progress shows verified outputs and approximate time remaining.

Split a single mono or stereo FLAC with a matching UTF-8 CUE into numbered FLAC tracks. GrooveTag verifies each decoded sample range before publishing the new folder. Only continuous INDEX 01 layouts starting at zero are supported.

This is a prerelease. Keep independent backups. Conversion never replaces your originals.

## Online lookup in 2.1

Use F9 → Combined to search iTunes and MusicBrainz concurrently, plus Discogs if configured. Load two editions and use the field menus to compare and combine values. Track fields require a unique disc and track match. Review one album folder at a time, with CD subfolders grouped together.

High resolution requests larger front artwork with a standard-size fallback. MusicBrainz back covers can be saved separately. A ten-minute memory cache speeds up repeat searches and track requests.

Help → Restart now appears only after a successful AppImage update. The existing status bar shortcut remains available. Both verify the replacement before reopening your music folder.

This is a prerelease. Keep independent backups and check the review before applying changes.

## Verified saves in 2.0

GrooveTag 2.0 RC 1 adds optional batch rollback, modification time preservation and Undo retention for F9 and To files. Reopen the affected folder to review interrupted saves. Rollback is best effort and skips externally changed files. Keep independent backups.

FFmpeg now checks encoded packets and decoded audio in one pass per stream. FFprobe independently checks changed artist, title and album values on MP3 and FLAC. The generated eleven-track FLAC cover test took 3.94 s versus 5.00 s in 1.9 on one Linux workspace.

Each Linux package has a Sigstore bundle. The 2.0 AppImage updater verifies the exact tagged release workflow and downloads a pinned Cosign helper once (about 148 MB). Older updaters use their existing checksum checks for this upgrade.

## Faster browsing in 1.9

Reopen a library using cached tags and read new or changed files in parallel. Adjust scan workers and artwork memory in Options. The default local cache stores paths and tags, including lyrics. See [cache controls](GUIDE.md#faster-library-browsing-and-filtering) and [performance results](PERFORMANCE.md).

## New in 1.6 through 1.8

- [Multi-disc matching and classical tags](GUIDE.md#multi-disc-matching-and-classical-tags) add optional disc inference and five new fields.
- [Export queues, album gain and cropping](GUIDE.md#portable-export-queue-album-gain-and-artwork) help prepare portable libraries.
- [Synchronized lyrics, saved searches and Watch](GUIDE.md#synchronized-mp3-lyrics-saved-searches-and-folder-watch) add karaoke timing to MP3 files and let you review library changes.

## Start with a copy of one album

1. Open the album folder. Expand discs to inspect titles. Check a folder to include its matching descendants. **Show All** reveals previously checked files hidden by filters.
2. Use **F5** for one track, **Ctrl+F4** for a batch, **F4** to rename or **Shift+F4** to extract tags from filenames. Preview target paths before applying changes.
3. Press **F9** to compare a release from iTunes, MusicBrainz or Discogs. To change only the cover, leave text fields unchecked and select **Embed cover**. Review the files and apply in that window.
4. Check the verification result. **By default, successful F9 and To files batches remove their temporary backups and cannot be undone.** Keep independent copies. See [recovery](GUIDE.md#recovery) before retrying an interrupted write.

## Running

**Tag and artwork writes require ffmpeg and ffprobe on PATH.** Install the FFmpeg package using your Linux distribution's package manager, for example `sudo apt install ffmpeg` on Ubuntu or Debian. The AppImage uses these programs locally for every tag edit. Browsing and filename-only moves work without them.

This early release writes to your music files. Start with copies and review the preview before saving.

Download the x86-64 AppImage and its matching SHA-256 file from [GitHub Releases](https://github.com/Bolkarr/GrooveTag/releases). Open a terminal in the download folder and run

    sha256sum -c GrooveTag-2.8.4-rc.1-x86_64.AppImage.sha256
    chmod +x GrooveTag-2.8.4-rc.1-x86_64.AppImage
    ./GrooveTag-2.8.4-rc.1-x86_64.AppImage "$HOME/Music"

On systems without FUSE use

    ./GrooveTag-2.8.4-rc.1-x86_64.AppImage --appimage-extract-and-run "$HOME/Music"

The release targets x86-64 Linux with glibc 2.31 or newer, libgcc, a desktop session with OpenGL, and system X11 or Wayland libraries. Install curl for online lookups. No Rust or Python installation is required to run the AppImage. The development builds under Actions use the runner's system libraries and may have different requirements.

To build from source, use current stable Rust and Cargo, a C linker, and standard Linux desktop libraries. On Ubuntu or Debian typical prerequisites are build-essential, pkg-config, libxkbcommon-dev, libwayland-dev, libx11-dev, libgl1-mesa-dev and curl. Build the tagged source with these commands.

    git clone https://github.com/Bolkarr/GrooveTag.git
    cd GrooveTag
    git switch --detach v2.8.4-rc.1
    cargo build --release --locked
    ./target/release/groovetag "$HOME/Music"

## Explore the library tools

| Task | Guide |
|---|---|
| Find missing art, compare covers and resize images | [Album audit](GUIDE.md#album-audit-and-artwork) |
| Identify unfamiliar tracks and distinguish editions | [F10 identification](GUIDE.md#identify-tracks-with-f10) and [F9 matching](GUIDE.md#choose-an-edition-with-f9) |
| Play a queue, export a portable collection or level playback | [Playlists](REFERENCE.md#playback-and-playlists) and [ReplayGain](GUIDE.md#portable-exports-and-replaygain) |
| Convert lossless sources to FLAC, ALAC, WAV or MP3 | [Presets](GUIDE.md#convert-lossless-files) and [verification](GUIDE.md#conversion-verification) |
| Check an archive and investigate duplicates | [Baselines](GUIDE.md#archive-protection) and [scheduled verification](REFERENCE.md#scheduled-verification) |
| Edit timed lyrics and preview cleanup rules offline | [LRC and automation](GUIDE.md#timed-lyrics-and-automation) |
| Update, restart or roll back the AppImage | [Update policy](GUIDE.md#automatic-updates) |

![Timed lyric editor with sample timestamps and playback controls](docs/Timed-lyrics.png)

## Documentation

[User guide](GUIDE.md) · [Formats, fields and masks](REFERENCE.md) · [Changelog](CHANGELOG.md) · [Roadmap](ROADMAP.md) · [Task list](TODO.md) · [Feature review](FEATURE-REVIEW.md) · [Contributing](CONTRIBUTING.md)

## License

GrooveTag is free software under the [GNU General Public License](LICENSE), version 3 or any later version. Album artwork and catalog data remain subject to their respective terms.
