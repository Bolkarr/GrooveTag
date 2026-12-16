## First album

Start with a copy of one album and keep an independent backup. Install FFmpeg and FFprobe for verified saves, FFplay for playback and curl for web searches. Open a folder in the address bar. Enable Subfolders for a collection. Use the checkbox above the file list to check visible tracks. A filter can hide checked tracks. Use Show All before applying a batch.

## Shortcuts

F4 — Rename files from tags.
Ctrl+F4 — Edit multiple tracks.
Shift+F4 — Read tags from filenames and folders.
F5 or double-click — Edit the focused track.
Ctrl+F5 — Open all supported fields for checked tracks.
F8 — Hide or show the tool panel.
F9 — Search online releases.
Ctrl-click toggles a row. Shift-click selects a range. Shift-click a column heading to extend the sort.

## Tag and rename

Check only the fields you intend to edit. A checked empty value clears that field. Review numbering, trim and swap settings too. Use Preview to inspect every change. Apply in the editor can save immediately. Wait for verification before starting another operation.

For a file named 02 - Café.flac, use Shift+F4 with %6 - %2 to extract track and title. To organize by album artist and album, use F4 with %aa/%3/%6 - %2. The extension is automatic. Nested paths start at the open folder. Resolve missing values and duplicate destinations before saving.

## Online lookup and artwork

F9 fills in search terms from the current selection. Clear the year to find reissues. Search sends the terms to the chosen provider. Select a release and compare track count, disc and duration. Get downloads the cover. Choose Load tags or Embed cover or both. Load Album stages changes for review. Use Match tracks to correct the order. A folder image is shared, while embedded art belongs to each file.

For lyrics, open F5 and choose Lyrics. Check artist and title before searching. Export timed lyrics to an LRC file for karaoke. Sidecar exports are separate from tag undo.

## Archive and playback

Tools → Archive tools works on checked files. Export a JSON backup before cleanup. It contains displayed metadata only. CSV import uses matching paths and column names. Test replacement rules on a few tracks. Preview again before repeating a rule.

Playlist → Playback and playlists can queue checked tracks in list order. Load the original playlist after a rename to remap missing paths from the latest Undo batch. Review and save a new UTF-8 playlist. Preserve the original.

## Recovery

The space estimate includes full backups, temporary staging and room for metadata. Quotas, concurrent writes and format overhead can still cause failure. Stop lets the current file finish. Earlier successful files stay changed. Undo restores the last recorded batch while its backups and installed files remain unchanged. Exit normally to retain Undo across restarts.

After interruption, refresh and check the original tracks. Open Archive tools → History. For a tag-only batch, select its journal and preview Resume or Restore journal. For moves, artwork and conversions, inspect the originals under .groovetag-backups. Copy originals to a separate location before resolving conflicts. Never delete that folder while recovery is pending.

## Migration and removal

From 0.9, close the old app normally. Copy the settings file under ~/.config/groovetag/browser.json or your XDG configuration directory. Keep the music paths and .groovetag-backups unchanged. Verify the downloaded checksum, switch to the new executable and test on copies. Avoid running two versions at once.

From Tag&Rename, recreate saved masks with Linux / separators. Check the preview and test one album before changing a library. Playlists with Windows drive paths need local paths first. Existing ID3v2.3 and v2.4 tags keep their version on ordinary edits. Conversion can discard unsupported frames.

To uninstall an AppImage, close it and remove the executable. For installed packages use your package manager. Retain settings and backups until all pending changes are verified.
