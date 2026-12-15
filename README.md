# GrooveTag 0.3.0 alpha 1

A Linux music tag editor written in Rust with egui and Lofty. GPL-3.0-or-later. Independent project inspired by Tag&Rename.

![GrooveTag rename view](UI.png)

## Running

This early release writes to your music files. Start with copies and review the preview before saving.

For a preview build, open a successful [Linux CI run](https://github.com/Bolkarr/GrooveTag/actions/workflows/ci.yml) while signed in to GitHub. Download the Linux preview artifact, unzip it and extract the tarball. From the extracted directory run

    ./groovetag "$HOME/Music"

The prebuilt development binary targets x86-64 Linux with glibc 2.39 or newer and a graphical session with OpenGL. Install curl for online lookups. No Python installation or account is required.

To build from source, use current stable Rust and Cargo, a C linker, and standard Linux desktop libraries. On Ubuntu or Debian typical prerequisites are build-essential, pkg-config, libxkbcommon-dev, libwayland-dev, libx11-dev, libgl1-mesa-dev and curl. Then run:

    git clone https://github.com/Bolkarr/GrooveTag.git
    cd GrooveTag
    cargo build --release --locked
    ./target/release/groovetag "$HOME/Music"

## First album

Start with a copy of an album. Type or drop a folder, open a subfolder on the left, or click Up. Subfolders toggles recursive scanning. Changing folders or refreshing clears edits. Wait for the scan to finish or cancel it from the status bar. A cancelled scan keeps the previous list.

* Click a row to inspect artwork. Check boxes or Ctrl-click to select tracks. Shift-click selects a range and Ctrl+Shift-click adds a range. Double-click or press F5 to edit one track. Reset edits before switching that edit to another selection.
* Select visible replaces the selection. Invert toggles visible tracks. Filtering and Hide checked keep hidden tracks in the batch. Show all reveals them. Check the warning in Preview before saving.
* Click a column heading to sort. Shift-click another to add a sort key. Drag header separators to resize. Columns controls order and visibility. Right-click a row to change its position for numbering or online matching.
* Use F8 to collapse the tools. View restores closed covers. Options has compact rows, light mode and hidden folders. On normal exit the app saves layout, recent paths and favorites locally in `$XDG_CONFIG_HOME/groovetag/browser.json` (usually `~/.config/groovetag/browser.json`).

* F4 renames selected files. Try `%1 - %2` or `%aa/%3/%6 - %2`. A single name stays beside the original. A multi-part mask creates folders relative to the open folder and moves selected files into them. Nonmusic files and old directories stay put. Extensions are automatic.
* Ctrl+F4 edits tags. Blank inputs keep values. Type `<clear>` to remove a field. Auto numbering follows list order. Reset edits before switching from a single-track edit to a batch if you do not want to copy its values.
* Shift+F4 reads the end of a path without the extension. Try `%1/%3/%6 - %2` for Artist/Album/02 - Title.flac. Choose unambiguous separators. Use the displayed mask guide. Filename, sequence, bitrate and duration are ignored on import.
* F9 searches iTunes or MusicBrainz. Type artist and album or use selected tags, press Search, choose a release and click Get tags or Get cover independently. Sort by disc / track first if possible. The first selected row receives the first unskipped track. Review every title, especially where filename sorting puts 10 before 2. Excess selected files block the preview. Release-group artwork may differ from your pressing.
* Drop a JPEG or PNG onto Folder art to preview it, then Save to create a new image file or Embed to queue it for checked tracks. Dropping an image elsewhere immediately queues it for embedding. Use Reset to discard it. Artwork tools also imports folder.jpg or exports to folder.jpg or folder.png without overwriting. A queued cover applies across tabs until reset. MP4 stores untyped artwork, so the first image is treated as the front cover.
* Preview changes lists each path and changed value. Apply changes writes verified copies. Undo restores the latest batch in this session, preserving backup files.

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
