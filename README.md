# GrooveTag 0.3.0 alpha 3

A Linux music tag editor written in Rust with egui and Lofty. GPL-3.0-or-later. Independent project inspired by Tag&Rename.

![GrooveTag rename view](UI.png)

## Running

This early release writes to your music files. Start with copies and review the preview before saving.

Download the x86-64 AppImage and its matching SHA-256 file from [GitHub Releases](https://github.com/Bolkarr/GrooveTag/releases). Open a terminal in the download folder and run

    sha256sum -c GrooveTag-0.3.0-alpha.3-x86_64.AppImage.sha256
    chmod +x GrooveTag-0.3.0-alpha.3-x86_64.AppImage
    ./GrooveTag-0.3.0-alpha.3-x86_64.AppImage "$HOME/Music"

On systems without FUSE use

    ./GrooveTag-0.3.0-alpha.3-x86_64.AppImage --appimage-extract-and-run "$HOME/Music"

The release targets x86-64 Linux with glibc 2.31 or newer, libgcc, a desktop session with OpenGL, and system X11 or Wayland libraries. Install curl for online lookups. No Rust or Python installation is required to run the AppImage. The development builds under Actions use the runner's system libraries and may have different requirements.

To build from source, use current stable Rust and Cargo, a C linker, and standard Linux desktop libraries. On Ubuntu or Debian typical prerequisites are build-essential, pkg-config, libxkbcommon-dev, libwayland-dev, libx11-dev, libgl1-mesa-dev and curl. Then run:

    git clone https://github.com/Bolkarr/GrooveTag.git
    cd GrooveTag
    git switch --detach v0.3.0-alpha.3
    cargo build --release --locked
    ./target/release/groovetag "$HOME/Music"

To package a local build, install libxkbcommon-x11-0 and squashfs-tools with zstd support and run `packaging/appimage.sh` from the repository root. It checks the AppImage runtime against a pinned digest before packaging. If the upstream continuous asset changes, supply a matching local file via `APPIMAGE_RUNTIME` or review the upstream release and update the digest. The AppImage and checksum appear in `dist/`. The output inherits the build host’s glibc requirements.

## First album

Start with a copy of an album. Type or drop a folder, open a subfolder on the left, or click Up. Subfolders toggles recursive scanning. Changing folders or refreshing clears edits. Wait for the scan to finish or cancel it from the status bar. A cancelled scan keeps the previous list.

* Click a row to inspect artwork. Check boxes or Ctrl-click to select tracks. Shift-click selects a range and Ctrl+Shift-click adds a range. Double-click or press F5 to edit one track. Back returns to the batch editor with changes staged. Reset edits before switching that edit to another selection.
* Select visible replaces the selection. Invert toggles visible tracks. Filtering and Hide checked keep hidden tracks in the batch. Show all reveals them. Check the warning in Preview before saving.
* Click a column heading to sort. Shift-click another to add a sort key. Drag header separators to resize. Columns controls order and visibility. Right-click a row to change its position for numbering or online matching.
* Use F8 to collapse the tools. View restores closed covers. Options has compact rows, light mode and hidden folders. On normal exit the app saves layout, recent paths and favorites locally in `$XDG_CONFIG_HOME/groovetag/browser.json` (usually `~/.config/groovetag/browser.json`).

* F4 renames selected files. Try `%1 - %2` or `%aa/%3/%6 - %2`. A single name stays beside the original. A multi-part mask creates folders relative to the open folder and moves selected files into them. Nonmusic files and old directories stay put. Extensions are automatic.
* Ctrl+F4 edits tags. Typing checks a field. Unchecked fields keep their values. A checked blank removes a field. Trim all, Swap and Auto track are separate operations. Copy from Focused File loads values unchecked. Use Edit All Supported Tag Fields to choose which ones to apply. Auto numbering follows list order. Reset edits before switching from a single-track edit to a batch if you do not want to copy its values.
* Shift+F4 reads the end of a path without the extension. Try `%1/%3/%6 - %2` for Artist/Album/02 - Title.flac. Choose unambiguous separators. Use Mask Editor to insert variables. Try `%d - %1 - %2` to skip a prefix, `%cp` for composer and `%co` for conductor. Filename, sequence, bitrate and duration are ignored on import.
* F9 searches iTunes or MusicBrainz. Type artist and album or use selected tags, press Search, choose a release and click Get tags or Get cover independently. Sort by disc / track first if possible. The first selected row receives the first unskipped track. Review every title, especially where filename sorting puts 10 before 2. Excess selected files block the preview. Release-group artwork may differ from your pressing.
* Drop a JPEG or PNG onto Folder art to preview it, then Save to create a new image file or Embed to queue it for checked tracks. Dropping an image elsewhere immediately queues it for embedding. Use Reset to discard it. Artwork tools also imports folder.jpg or exports to folder.jpg or folder.png without overwriting. A queued cover applies across tabs until reset. MP4 stores untyped artwork, so the first image is treated as the front cover.
* Preview, Rename, Save Tags and Write Tags open a review showing each path and changed value. Apply changes writes verified copies. Undo restores the latest batch in this session, preserving backup files.

## Archive safety and limits

Each modified file is copied into its own unique directory under .groovetag-backups in the open folder with its relative path preserved. Keep a separate backup. Allow enough space for all originals and a staging copy. For manual recovery, move the edited file aside and copy its backup back to the original path. A batch stops at the first failure. Earlier changes remain. Avoid concurrent writes and use trusted folders on a local filesystem with hard links. Ownership, permissions, timestamps, tag revisions and format-specific fields can change. Multiple values show the first value and editing replaces that field. Linked files and hidden subdirectories are skipped. Recursive scans run in the background. Folder tree expansion, reading a focused cover and saving files can still block the window. For large archives work album by album.

Generated-file tests cover MP3, FLAC, Ogg Vorbis, Opus, M4A, WAV, AIFF, WavPack and Speex. Other Lofty formats including APE, Musepack, AAC and MP4 are best effort. WMA/ASF, protected media, DSF, True Audio, OptimFROG and explicit legacy ID3 version management are outside this release. Unicode paths and tags are supported subject to available glyphs. No claim of full Tag&Rename compatibility.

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
