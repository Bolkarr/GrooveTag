## GrooveTag 2.8.4 release candidate

Use Help to check your running version. Use the sections below to review the current features.

## Places and favorites

- Places now spans the folder pane and shows Home, Downloads and starred folders. Drag the divider to resize Places. Each pane shows scrollbars only when its content overflows.
- Favorites save immediately to favorites.json in the GrooveTag configuration folder. The first launch imports existing favorites from browser.json, even when other preferences are incompatible.
- Tools, folder art and file art stay visible. Removed the View menu, F8 toggle and artwork hide controls.
- Standardized button text and height throughout the application, including Reset edits and the folder controls.

## Editing and file operations

- Tag and cover batches default to eight parallel files. Choose 1–16 under Options → Parallel tag writes. Renames stay sequential. Backup, audio verification and recovery checks remain enabled.
- The Tag Editor opens with populated shared values checked. Mixed and empty fields stay unchecked. Close discards pending edits. Save and Previous and Save and Next remain available for individual tracks.
- Browse previews a local JPEG or PNG. Apply reviews the cover change for checked tracks. Columns sits beside Open, folder controls share a row, and Find contains search and watch controls.
- Resize the conversion window to see more destinations. Convert and Cancel share a row. Conversion and ReplayGain start with up to eight workers, limited by available CPUs.
- Online batch completion places Close in the lower right.

## Track comparison and verification

In F9, load the album tracks and click a track title. Up and Down select the previous or next track for comparison without changing the order. The arrow buttons beside a track still move it. While typing, click a track again to resume keyboard comparison.

MusicBrainz may temporarily return HTTP 503. GrooveTag retries transient responses up to four times with increasing delays. If retries fail, wait a minute or use another provider.

When a backup stamp changes during an edit, GrooveTag checks the original SHA-256 against a stable reread before installing the staged file. If the backup contents differ or the file keeps changing, check the original and recovery report and pause synchronization before retrying. Leave recovery copies in place until verified.

## First album

Start with a copy of one album and keep an independent backup. Install FFmpeg and FFprobe for verified saves, FFplay for playback and curl for web searches. Open a folder in the address bar. GrooveTag includes non-hidden subfolders automatically and skips symlinks. Use the header checkbox to select all matching tracks, including collapsed branches. A filter can hide checked tracks. Use Show All before applying a batch.

## Browse drives and folders

The lower-left folder tree now starts at the Linux filesystem root (/). Use + and − to browse drives and folders without scanning music. Click a folder name to load it in Address and the main file list.

Up opens the parent with its immediate folders and audio files. Use Load all subfolders to include nested albums from that view. System roots such as / and /mnt stay in direct browsing mode. Opening an ordinary music folder still loads its nested tracks for batch editing.

Root / scrolls the tree to the top without changing the music list. Current reveals the open folder again. Refresh tree reloads folder names only. The regular Refresh keeps the current scan scope. In Current folder only mode, the header checkbox applies to the tracks loaded directly in that folder. Choose Load all subfolders first for a collection-wide edit.

## Batch editing a collection

1. Open **Country** and wait for scanning to finish. The file list follows the folders on disk, for example **Artist → Album → CD 1 → 01.flac**. Folders without supported tracks are omitted. Sort headers sort tracks within each folder.
2. Click a folder name or its plus/minus control to expand or collapse it. The checkbox at the left selects the matching tracks in that branch at every depth. Counts include collapsed tracks. A dash marks a partial selection.
3. For the whole collection, clear filters with **Show All** and check the box beside **File name**. When filtering, checkbox changes apply only to matching tracks. Previously checked tracks outside the filter remain checked and will also be edited.
4. Choose **Multi File Tag Editor** (Ctrl+F4), check only **Genre**, enter **Country** and click **Save Tags**. Check the paths, track count and changed fields before **Apply changes**. Keep the drive connected until verification finishes.


## Shortcuts

F4 — Rename files from tags.
Ctrl+F4 — Edit multiple tracks.
Shift+F4 — Read tags from filenames and folders.
F5 or double-click — Edit the focused track.
Ctrl+F5 — Open all supported fields for checked tracks.
F9 — Search online releases.
F10 — Identify checked tracks by fingerprint.
Ctrl-click toggles a row. Shift-click selects a range. Shift-click a column heading to extend the sort.

## Tag and rename

Check only the fields you intend to edit. A checked empty value clears that field. Review numbering, trim and swap settings too. Use Preview to inspect every change. Apply in the editor can save immediately. Wait for verification before starting another operation.

For a file named 02 - Café.flac, use Shift+F4 with %6 - %2 to extract track and title. To organize by album artist and album, use F4 with %aa/%3/%6 - %2. The extension is automatic. Nested paths start at the open folder. Resolve missing values and duplicate destinations before saving.

## Online lookup and artwork

Check the files you want to update, then press F9. F9 opens a separate movable window with normal edge resizing. GrooveTag requests initial centering over the main window when coordinates are available. On Wayland the desktop may choose the position and decorations. Every field and the cover start unchecked.

For multiple checked folders, choose the album folder at the top. CD 1 and CD 2 share their parent. Check that the selected folder contains only the intended edition. Switching folders resets field and artwork selections. After saving, reopen F9 to review another folder.

1. Search by artist and album. Clear the year to find reissues. Combined sends the query to iTunes and MusicBrainz concurrently and to Discogs when a token is configured. To limit what you share, select one provider. Barcode and direct release ID are single-provider options.
2. Choose an edition and load its tracks. Drag the horizontal grip to make the track list taller. Drag the vertical grip to adjust the track list width. Select a track to compare **Current file** and **Online release**. The online title is editable. Hover over long values to read them. **Show all local fields** includes the rest of the 82 editor fields for reference.
3. The up and down arrows reorder online tracks for matching in list order. They never move your files. **Skip** ignores leading online tracks. **Match disc and track numbers** uses positions instead of row order. Check the matched filename before applying.
4. Check only the fields you want. Each choice applies across the checked files, including hidden ones. **All tags** selects or clears all 11 import fields. A dash means no value is available. Missing online information never clears a local value. **Fill empty fields only** protects populated tags.
5. For artwork alone, leave the text fields unchecked, click **Get** and then **Embed cover**. Artwork is independent of All tags. Check the edition and image even when you are importing no text.
6. Choose **Review changes**, inspect the target paths and changes, then **Apply changes**. Watch each file progress through backup, writing, audio verification and installation. Choose **Close** when finished. Packet data and decoded samples are checked separately for each stream before the original is replaced.

Load tracks for two or more editions, then select your base release. Each importable field has a menu showing alternative values and release IDs. Choose a source and check that field to apply it across matched files. Artist, title, disc and track require unique disc and track positions in the alternative edition. Review the source IDs and proposed edits. Switching the base clears source overrides.

Choose **High resolution** before downloading a front cover. GrooveTag tries original Cover Art Archive or 3000 px iTunes artwork. Check pixel dimensions and the size limit before embedding. For a MusicBrainz release with back artwork, use **Get back cover** then **Save back cover**. This creates Back.jpg or Back.png in a single selected folder without overwriting existing files or embedding the back as the front.

Scroll below the tags to compare both images, dimensions and sizes. On the main window choose **To files** under the folder cover to review embedding in checked tracks. **To folder** under file art defaults to Cover.jpg. Use a new JPG or PNG name to avoid overwriting an image.

Tag and cover batches default to eight workers. Set Options → Parallel tag writes from 1 to 16. Rename jobs run sequentially. Stop prevents new jobs and allows active jobs to finish. Stopping retains recovery files even when the final worker finishes. Before cleanup, GrooveTag checks the journal, backups and installed files for changes. By default a fully verified, uninterrupted batch removes its own temporary originals and journal, so Undo cannot restore that batch. Other recovery data stays in place. After refresh the checked tracks and focused image reflect the saved files.

For lyrics, open F5 and choose Lyrics. Check artist and title before searching. Export timed lyrics to an LRC file for karaoke. Sidecar exports are separate from tag undo.

## Timed lyrics and automation

**F5 → Lyrics** opens the single-track editor. **Open matching LRC** loads a UTF-8 file with the song’s stem and the lowercase .lrc extension. Alternatively search LRCLIB and choose **Edit timing**. Edit timestamps such as `[00:12.500]` alongside the lyrics. Multiple timestamps on a line are supported. **Play from start** launches FFplay and highlights the current line using elapsed time. Device startup latency may affect the preview. Click a line to stop and inspect its time. A positive shift in milliseconds delays the lyrics. **Save timed copy** writes song.lrc or song.edited.lrc when song.lrc already exists. Existing files are protected. Apply handles embedded plain lyrics separately. See Synchronized MP3 lyrics below for embedding timed cues.

Check songs and choose **Tools → Batch timed lyrics**. Search sends artist and title to LRCLIB. GrooveTag requires matching names and duration within three seconds, and favors the same album. Select a result to inspect its text. Check the ones you want to save. Stop cancels remaining searches after any request already in flight. LRC exports are separate from audio edits.

When renaming, review the matching LRC path. A same-stem .lrc moves with its track and follows Undo. Conflicts or shared source stems block the move. Keep independent backups and avoid concurrent changes. A power failure between the two moves may require manually reuniting the files.

For read-only automation, save rules in Archive tools and run the following command. It prints one JSON object per changed track and returns exit code 2 for errors or incomplete scans. No files are modified.

    groovetag --preview-rules "$HOME/Music" Genre rules.txt

Rules run top to bottom. For example, put `trim`, `spaces` and `country=>Country` on separate lines. Inspect the output before applying rules in Archive tools.

## Archive and playback

Tools → Archive tools works on checked files. Export a JSON backup before cleanup. It contains displayed metadata only. CSV import uses matching paths and column names. Test replacement rules on a few tracks. Preview again before repeating a rule.

Playlist → Playback and playlists can queue checked tracks in list order. Load the original playlist after a rename to remap missing paths from the latest Undo batch. Review and save a new UTF-8 playlist. Preserve the original.

## Recovery

The space estimate includes full backups, room for metadata and space for concurrent staging and possible rollback copies. Quotas, concurrent writes and format overhead can still cause failure. Stop lets active files finish. Earlier successful files stay changed. Successful F9 and To files writes clean up their own backups and have no Undo. For manual edits, Undo restores the last recorded batch while its backups and installed files remain unchanged. Exit normally to retain Undo across restarts.

After interruption, refresh and check the original tracks. Open Archive tools → History. For a tag-only batch, select its journal and preview Resume or Restore journal. For moves and artwork, inspect retained originals under .groovetag-backups. Conversion leaves the source in its original location. Copy originals to a separate location before resolving conflicts. Never delete that folder while recovery is pending.

## Migration and removal

Before upgrading, close the old app normally. Copy the settings file under ~/.config/groovetag/browser.json or your XDG configuration directory. Keep the music paths and .groovetag-backups unchanged. Verify the downloaded checksum, switch to the new executable and test on copies. Avoid running two versions at once.

From Tag&Rename, recreate saved masks with Linux / separators. Check the preview and test one album before changing a library. Playlists with Windows drive paths need local paths first. Existing ID3v2.3 and v2.4 tags keep their version on ordinary edits. Conversion can discard unsupported frames.

To uninstall an AppImage, close it and remove the executable. For installed packages use your package manager. Retain settings and backups until all pending changes are verified.

## Convert lossless files

Choose Convert on the toolbar and confirm the source scope, preset and destination. See Portable exports and ReplayGain for folder templates and profiles. Choose a separate destination for each preset. Existing files and conflicting output names block the batch.

Use MP3 320 kbps for a fixed rate or V0 for high-quality variable bitrate. V2, 256 and 192 kbps are smaller alternatives. MP3 supports mono and stereo here. High sample rates are converted to 44.1 or 48 kHz. FLAC, Apple Lossless and 24-bit WAV must reproduce the exact decoded integer samples. WAV omits artwork. Other formats attempt to copy compatible tags and the first embedded picture. Keep your originals, including any additional pictures and custom fields.

FFprobe checks the actual codec. FLAC, ALAC, APE and selected integer PCM sources are eligible. Mixed selections skip unsupported files. A lossless container cannot reveal whether its audio was previously compressed with a lossy codec. FFmpeg must include libmp3lame for MP3. Cancel allows active verifications to finish and keeps earlier completed outputs.

## Interrupted saves

Under Options, enable **Roll back batch on error or Stop** to try restoring completed jobs in reverse completion order after active workers finish. A late stop can arrive after the rollback decision. A crash or external change can leave a partially updated album. **Preserve file modification times** keeps the original modification time on edited music files. **Keep originals for F9 and To files (Undo)** uses extra disk space. All three options start off.

Open the same library root and choose **Interrupted save • Review backups**. Select a pending journal and choose **View backups** to compare original and backup paths. A recorded backup does not prove installation finished. Check files before restoring. Confirm **Mark reviewed** only after resolving the interruption. This clears the marker and keeps the backups. Storage must support directory sync.

## Automatic updates

From 2.0, the updater requires GitHub’s asset digest and a Sigstore bundle for the exact tag. The first update downloads a pinned Cosign executable into the private cache. If verification fails the existing application stays installed. To verify a manual download with Cosign, download the adjacent signature bundle and run

    cosign verify-blob --bundle GrooveTag-2.8.4-rc.1-x86_64.AppImage.sigstore.json --certificate-identity https://github.com/Bolkarr/GrooveTag/.github/workflows/appimage.yml@refs/tags/v2.8.4-rc.1 --certificate-oidc-issuer https://token.actions.githubusercontent.com GrooveTag-2.8.4-rc.1-x86_64.AppImage


Starting with 1.0 RC 2 the AppImage checks GitHub on startup using curl. Help shows the status and lets you disable startup updates or check manually. Release candidates accept newer release candidates and stable versions. Stable builds accept stable releases only. Package installations use their package manager.

Choose **Help → Restart now** or **Restart now** in the status bar after an AppImage update to reopen the current folder. Finish active work first. On launch, GrooveTag corrects an older standard GrooveTag-VERSION-x86_64.AppImage name to match the running release. Custom names are preserved. Existing destinations are never replaced. Check Help for the running version and any naming error. Update shortcuts that refer to an old path, or use a stable custom name such as GrooveTag.AppImage. The updater keeps the most recent recognized AppImage backup beside the executable. After the updated build exits normally, the next launch of that same build and path removes the backup. A crash before the first clean exit leaves the backup in place. Linked, modified and unrecognized backup files are left alone. This policy does not remove music recovery files. To roll back, disable updates and copy the backup to a new executable AppImage name before the second launch. Keep the executable in a writable folder. Never start an untrusted download.

## Conversion verification

Every conversion must pass verification. There is no bypass. MP3 takes longer because GrooveTag repeats the encode at the chosen preset and compares the encoded audio payloads by SHA-256. It also decodes the file and checks sample rate, channel count and duration. The MP3 is still lossy. Lossless output must reproduce every decoded integer sample at the original sample rate and channel count.

For all presets, GrooveTag checks artist, album and title when present in the source container tags. It verifies the first embedded image when copied. WAV omits artwork. Additional metadata and extra images may be lost. Retain the originals.

Use Save verification report before closing the window or starting another conversion. The report is written in the open library folder. It contains paths, verified presets, original and output SHA-256 values and any failures. Keep it private if paths or track names are sensitive. A later tag edit changes the whole-file checksum.

## Archive protection

Open the top folder of your music collection. Choose Tools → Archive protection. The scan covers supported audio extensions in this folder and all non-hidden subfolders, regardless of the file list filters or selection. It skips symlinks, hidden folders and GrooveTag backups. Use a local copy or a mounted library that remains connected. Leave the files unchanged while scanning.

1. Choose Scan archive. GrooveTag reads and decodes each file locally with FFmpeg and FFprobe. Cancel stops after the current file. Unreadable tracks block baseline creation. Check the report for missing codecs, unsupported streams and possible corruption.
2. Inspect All results. If you trust this copy, choose Save new baseline. The default is .groovetag-baseline.json in the open folder. You can enter an absolute path on another drive. Existing files are never replaced. Keep a separate copy of the baseline and an independent music backup.
3. Later, open the same root folder and choose Compare with baseline. Review changes before accepting them. The scan leaves the reference intact. To record legitimate changes, save a new baseline under a different name and select that name for subsequent checks.
4. Export full CSV report saves paths, findings and checksums in the library folder. Treat reports and baselines as private.

Same audio • file changed means the file bytes changed while the decoded audio, rate and channel count matched. A tag or cover edit can do this. Audio changed warrants investigation. Possible move means one missing path and one new path have the same full-file checksum. Ambiguous moves remain separate findings. A decoder update can affect sample comparisons.

**Workers** controls parallel decoding, up to four files or the available CPU count. Choose **Auto** to estimate a worker count for the open folder from CPU availability, memory and storage. Choose one on a slow mount. Cancel waits for active files. The command-line verifier continues to run serially.

Select **Spectra • hover a result path** before scanning. Hover over a file path in All results to see its plot. Choose **Spectrum** to filter for advisories about bandwidth or possible clipping. This samples the first channel at 44.1 kHz or above. Silence and very short recordings may produce no finding. A warning can reflect historical recording equipment, instruments or mastering. Absence of a warning cannot establish lossless provenance. Warnings appear in the full CSV and stay separate from baseline changes.

## Compare duplicates

Exact copy means matching file SHA-256. Identical PCM means matching decoded samples, rate and channel count with different file bytes. Neither is a recommendation to delete. Check artwork, credits and playlist references.

Enable the Chromaprint option before scanning to look for similar recordings across formats. The local check uses up to the first 90 seconds of tracks with similar durations. It allows a shift of up to 24 fingerprint frames with at least 128 overlapping frames. For 64–127 overlapping frames the limit is four. Shorter overlaps are excluded. It needs an FFmpeg build with the Chromaprint muxer. Short, silent, edited or time-shifted tracks may not match. Similar intros can cause false matches. Use Duplicates → Compare and the A and B Play buttons to listen with FFplay. Nothing is uploaded or automatically removed.

## Identify tracks with F10

Check the untagged files and leave your tagged reference recordings unchecked. Hidden checked files are included. Press F10 or use Tools → Identify tracks. Choose Local library and Identify checked files. This compares the first 90 seconds against titled tracks in the open library with similar duration. No key or network is needed for local matching.

For songs you do not have locally in tagged form, choose AcoustID + MusicBrainz. Register an AcoustID application and enter its application key. A user submission key is different. Confirm the lookup each time. GrooveTag sends a fingerprint generated from up to 120 seconds and the track duration for each checked file. It does not upload the audio file, tags or filename. Stop prevents further lookups after the current request.

Choose a candidate or leave Skip this file selected. Select single matches chooses files with just one suggestion. It does not establish that the suggestion is correct. Listen and review alternate recordings, especially remasters and compilations. The displayed AcoustID percentage is a similarity score. A release group may represent several editions.

Preview tags shows the proposed artist, title and album changes. Existing values are preserved unless you enable replacement. Queued artwork must be reset first. Only Apply changes writes the files. Use F9 afterward to find the exact edition and artwork.

## Choose an edition with F9

Check one album and arrange files in disc and track order. For MusicBrainz, enter a barcode including any leading zeros to override artist, album and year. Hover over Edition for details where available. Load all albums’ tracks, then choose Rank editions. Results sort by track-count difference and then the sum of absolute per-track duration differences in seconds (Δ). Missing durations cannot be scored. The selected edition stays selected, even if another edition ranks first.

For Discogs, select Discogs and enter a personal token using Get token. Search by artist, album and year, or enter a numeric release ID. Masters only switches the search and ID field to master releases. A master may not match your pressing. Inspect track order and artwork. Positions such as A1 are left out of numeric track fields. Only available, supported artwork URLs can be downloaded.

## Playback and batch scope

The main toolbar plays the focused track with FFplay. Play starts from the current focus. Pause toggles to Resume. Stop ends the queue.

Use Convert or ReplayGain and choose Checked files, Focused file or Open folder. Open folder includes filtered tracks and loaded subfolders. Check the count. Parallel files and Parallel tracks set simultaneous jobs, from one to the CPUs available to GrooveTag. The initial limit is eight or fewer. FFmpeg can use additional helper threads. Try one worker on slow network storage. Album loudness uses one ordered measurement.

## Portable exports and ReplayGain

Check your lossless originals and click **Convert**. The default sibling template `{folder} [{format}]` produces a folder such as `Album [MP3 320]`. Customize the name, enter a custom destination path, or select Save beside originals to keep each input directory and stem. Same-extension outputs beside originals are blocked. Preview the destination paths before starting. For a phone, choose MP3 V0, a dedicated output folder outside your library and a path mask such as `%1/%3/%6 - %2`. Leave the mask empty to preserve source paths. Choose M3U8 playlist and Recheck existing, type a profile name and click Save profile. Settings persist on normal exit. Use Load to recall them. Add profiles to the queue to run them in order.

Recheck existing reruns the audio comparison, checks source artist, album and title when present and compares the first embedded picture where supported. It does not synchronize other metadata. MP3 checks still require a fresh encode. Conflicts leave existing files untouched. After every checked track passes, GrooveTag writes GrooveTag.m3u8 with relative UTF-8 paths in selection list order. A different existing playlist is left intact. Use a new folder for changed selections or presets. Use a filesystem with hard link support.

For playback leveling, check mono or stereo MP3 and FLAC tracks, then **Tools → ReplayGain**. Use single-album mode only when all checked tracks, including hidden ones, belong to one album. FFmpeg's replaygain filter measures each track and, in album mode, the joined audio. Album analysis opens all selected inputs together. Analyze and preview tags, inspect the gain and peak values, then apply. Track mode retains existing album values. The player must support ReplayGain. This writes metadata only and uses the normal backup and audio verification process. Closing analysis discards results and stops after active measurements finish.

## Album audit and artwork

The summary covers all loaded tracks. Lyrics counts include nonempty plain lyrics tags or a nonempty regular lowercase .lrc sidecar. The audit does not validate lyric timing or count embedded synchronized lyrics alone. Artwork counts require a readable embedded cover. MP3 bitrates below 160 kbps are flagged for review. Export CSV includes bitrate, duration, bytes and coverage.

**Preview artist spellings** appears when checked tracks in the current album have suggestions. GrooveTag groups artist and album artist names across the loaded library by case and whitespace. A unique most frequent spelling is proposed. Ties are skipped. Review the names carefully, particularly stylized capitalization. Cancel leaves files unchanged.

**Check CD online** sends a derived disc ID to AccurateRip and sector offsets to CTDB. Choose the entire album in this dialog, regardless of checkboxes. Turn off Combine CD / Disc folders to check one CD at a time. Use a single complete audio CD with consecutive track numbers starting at 1, 16-bit 44.1 kHz stereo FLAC, whole CD sectors and no hidden lead-in. Results report the best single AccurateRip pressing and CTDB disc CRC separately. Zero matches or an unavailable lookup does not establish corruption. The feature never repairs or deletes files.


Open a folder. **Tools → Album audit and artwork** checks all loaded tracks, including hidden and unchecked rows. Close the window to stop the scan. Export CSV writes a new timestamped report under the open folder. It includes local paths, so review it before sharing.

Each group uses the containing folder and trimmed, case-insensitive album title. Separate disc folders are assessed separately. Untagged tracks in the same folder can fall into one group. The audit checks local tags only. Missing totals mean a missing final track cannot be inferred. Review missing or duplicate positions, conflicting totals, mixed years and album artists, missing credits and text containing a Unicode replacement character. Click an album warning to show that group, or a track warning to show matching rows. **Show All** clears the filter. Existing checkmarks are retained.

The audit compares embedded image bytes. Different encodings of the same picture may be flagged. A short edge below 500 pixels is considered low resolution. The first embedded picture is used when no front picture is marked.

1. Check the tracks to fix and open the audit. Select the album and confirm its folder.
2. Click an embedded image size, choose **Folder cover** for a local cover, folder or front image, or enter a JPEG or PNG path and click **Load**. Check the source thumbnail. Local files are limited to 32 MiB.
3. Online sources are available from the iTunes, MusicBrainz and Discogs buttons. Choose an edition, download its cover and return it to the audit. Discogs requires a personal token. Keep original dimensions or cap the longest edge at 500, 800 or 1200 pixels. Smaller pictures are never enlarged. Export writes cover.jpg or cover.png beside the tracks without overwriting an existing file.
4. **Preview album changes** fills missing artwork on checked tracks in this album, including filtered tracks. Optionally include unchecked tracks or improve smaller covers. The resized result must increase at least one dimension without decreasing the other. Unreadable embedded images are skipped. Pixel dimensions alone cannot establish image quality.
5. Review every target path and apply. Alternatively, Embed now starts verified writes directly using the same eligibility rules. The normal backups, per-file audio verification and undo apply to embedded changes. Separate CSV and image exports are outside tag undo.


## Troubleshooting a stopped write

An artwork journal records the planned paths and text fields. Identical before and after text is normal for a cover-only write. Files inside .groovetag-backups are untouched originals. Inspect the music files outside that directory for embedded artwork. Keep backups until you have checked the results.

A failed batch reports the failing path and error and tries to save a matching .error.txt beside the journal. Active writes may still finish. Inspect each result and retain recovery files for any partial batch. If a sync mount cannot provide reliable synchronization, do the work on local copies. Never edit the same files from another device during a write. Share the error text with personal paths removed when reporting problems.

## Multi-disc matching and classical tags

Open the parent album in Album audit and artwork and enable Combine CD / Disc folders. Sibling CD 1, CD 02 or Disc 2 folders with matching album titles can be reviewed together. In F9 enable Match disc and track numbers and Use CD / Disc folders to infer missing disc numbers for matching. Conflicting numbers block import. Review the mapping before applying. Folder inference alone leaves tags unchanged.

Use F5 → Classical for composer, conductor, work, movement, movement number, movement total and soloist. The five new fields use named MP3 text frames and Vorbis comments on FLAC. Older 77-field journals still restore their original fields.

## Portable export queue, album gain and artwork

In Convert, load a profile, check the preview and choose Add preview to queue. Repeat with another destination, then run the queued exports. Each entry keeps its planned files and settings. The queue runs in order using parallel workers within each entry. Conflicts or failed verification stop later entries. Completed files stay in place. Closing the window clears pending plans from memory.

**Resume after restarting.** Use **Add preview to queue → Save queue** before starting. This replaces the one saved queue. After restarting, open Convert, choose **Restore queue**, expand entries to check paths and run the queue. Existing outputs must pass verification again. If a source changed, rebuild the queue. **Clear queue** clears the current list. **Forget saved queue** deletes only the saved plan.

**Pause after active files** lets work in progress finish. Resume continues in the current session. Time remaining is based on elapsed time per verified file, including pauses. **Suggest workers** reads up to 16 MiB from the first selected source and adjusts the worker count based on throughput and available CPUs. Cache effects and slow output storage can skew this estimate. Adjust manually before starting.

**Portable copies.** Choose a cover limit to downsize the embedded front without enlarging it. Track ReplayGain measures the encoded copy and writes gain and peak metadata. Disable both options for WAV. Copy matching .lrc looks for a lowercase same-stem sidecar up to 4 MiB, verifies the copy and leaves conflicting files intact. A sidecar failure can leave verified audio in place. Correct the conflict and use Recheck existing. Save verification report records paths and checksums, so review it before sharing.

**Split a disc image.** Select one mono or stereo FLAC and leave the queue empty. Place a UTF-8 file with the same stem and lowercase .cue extension beside it. Use one FILE line naming the exact FLAC with WAVE type, consecutive AUDIO tracks and one INDEX 01 per track starting at 00:00:00. Choose **Split single FLAC by matching .cue**. This separate operation uses no export profile. It creates a sibling .tracks directory with numbered FLACs and basic tags. It needs temporary space for all outputs and one uncompressed track. INDEX 00, explicit gaps, fractional sample boundaries and multi-file layouts are rejected. Existing directories are never replaced.

In ReplayGain choose Calculate album gain and Separate by folder, album and album artist. Numbered CD and Disc folders share their parent. Review group membership first. Cancel stops scheduling and discards results after active measurements finish.

In Album audit and artwork select a source, enter pixels to trim from each edge and press Crop preview. Reload the source to reset. Crops use PNG. Check the resulting dimensions before export or embedding. Similar brightness warnings are approximate and never choose a replacement automatically.

## Synchronized MP3 lyrics, saved searches and folder watch

In F5 → Lyrics, open a matching LRC file or edit timing from a search result. For a single MP3, choose Embed / replace GrooveTag SYLT only and confirm Write timed lyrics now. This saves timing separately from staged edits. Plain lyrics are preserved. Open GrooveTag SYLT reads the embedded timing. ID3v2.3 and v2.4 use milliseconds. Existing third-party or multiple SYLT frames block replacement. Use LRC for other formats. Keep a backup before editing.

Open Find, choose a field and enter filter text, then use Saved searches → Save current filter. Restoring a search clears hidden-row and audit filters. Previously checked tracks remain checked. Settings persist on normal exit.

Watch checks the open tree every 30 seconds while the main window is idle. Review new, changed and missing paths before deciding to reload. Reload discards staged edits and selection. Monitoring stops when you change folders or exit. It never writes music or downloads tags. Changes are detected from filesystem metadata, so use archive verification for content checks.

## Faster library browsing and filtering

GrooveTag now caches metadata in a local SQLite database. Opening a folder still checks the directory tree and file attributes. New or changed tracks are read in parallel. Folder layouts, normalized search text and recently viewed artwork are reused in memory. Archive verification, conversion checks and audio comparisons still read real files. When writing from a cached listing, GrooveTag compares the cached fields with the verified backup before editing.

In Options, adjust Scan workers and Thumbnail cache (MiB). The default is up to four scan workers and 24 MiB of thumbnail textures. Try one worker on slow storage. Set the thumbnail limit to zero to disable reuse.

Cache metadata on disk is on by default. The private database under $XDG_CACHE_HOME/groovetag or ~/.cache/groovetag includes paths and tags, which can contain lyrics. It can retain entries for moved or deleted tracks. Disable the option, use Clear metadata cache and refresh for a fresh read. The cache contains no audio or artwork bytes. Unavailable or damaged caches fall back to reading files.

## Spectra and CPU fallback

In Tools → Archive protection, enable Spectra before scanning. Hover a result path to see a time and frequency plot. Brighter cells indicate more energy. Each column summarizes a 1024-sample window from the first channel, initially every half second. Long tracks use wider intervals to keep at most 128 columns. Scans sample audio at 44.1 kHz and above. A sustained full-scale peak in sampled audio can indicate clipping. Filtering, instrumentation and mastering can also explain unusual plots.

The scan shows the adapter name when Vulkan is active. **CPU fallback** shows the detected error. GrooveTag retries the affected batch and continues the rest of that scan on CPU. Selecting **CPU only** deliberately skips detection and produces no fallback warning. Check that the matching Vulkan driver is installed and your account can access the render device under /dev/dri. Restart the scan to retry, or select CPU only before scanning. The scanner checks the first transform in every batch and retries failed batches on CPU. Hardware acceleration applies only to spectral analysis. Hashes, tagging, conversion and audio verification remain independent.

Album audit checks the edge contrast of a 96×96 grayscale thumbnail. Simple or deliberately soft covers may show low detail. The suggestion favors detailed, large images among covers with similar brightness patterns. Compare visually before embedding.
