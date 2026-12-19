# GrooveTag architecture review

Reviewed [main at 5f212e4](https://github.com/Bolkarr/GrooveTag/tree/5f212e4) against [2.8 RC 1](CHANGELOG.md). This is a source review. The findings below describe control flow and risks. No failure was reproduced against a user's collection.

**Recommendation.** Keep one Rust application and introduce smaller internal modules around the operations most likely to affect files. Start with the handoff between preview and save. Keep the existing verification, installation and recovery checks in place throughout. A workspace split, plugin system or UI rewrite would make these changes harder to verify.

## Where responsibilities live

The snapshot contains 18,979 lines across 31 Rust files including tests. Fourteen files extend App. The larger risk is how many operations depend on the same mutable editor state.

| Area | Current owner | Boundary to preserve or introduce |
|---|---|---|
| Application and UI | [main](src/main.rs), [classic](src/classic.rs), [editor](src/editor.rs) | Keep shortcuts, dialogs, focus and rendering in UI code. Pass explicit requests to operations. |
| Library and selection | [browser](src/browser.rs), [cache](src/library/cache.rs), [watch](src/watch.rs) | Capture checked paths when preparing work. Revalidate file identity before applying it. Never derive the target list from the visible rows alone. |
| Metadata and paths | [library](src/library.rs), [metadata](src/library/metadata.rs), [matching](src/matching.rs) | Keep format rules and mask interpretation independent of UI state. Preserve the distinction between unchecked, cleared and changed fields. |
| Save and recovery | [integrity](src/library/integrity.rs), [space](src/library/space.rs), [archive](src/archive.rs), [recovery](src/recovery.rs) | Keep validation, backup, staging, verification and installation in the file layer. Move worker coordination out of App. |
| Audio and conversion | [convert](src/convert.rs), [queue](src/convert/queue.rs), [CUE](src/convert/cue.rs), [gain](src/gain.rs), [media](src/media.rs) | Share decoding primitives where checks agree. Keep playback, lossless comparison, lossy repeat encoding and publication separate. |
| Online providers | [online](src/online.rs), [Discogs](src/discogs.rs), [sources](src/web/sources.rs), [web](src/web.rs), [recognition](src/recognition.rs), [lyrics](src/lyrics.rs) | Keep requests, caching and merging separate from window lifetime, field selection and write approval. |
| Artwork | [album audit](src/albums.rs), web, main, export queue | Move image decoding and resizing into a UI-independent module. Keep textures in the UI. |
| Archive analysis | [protection](src/protection.rs), [spectra](src/protection/spectrum.rs), [Vulkan](src/protection/gpu.rs), [CD checks](src/albums/disc.rs) | Keep advisory computations read-only and independent of the CPU checks used to approve edits. |
| Settings and updates | browser Prefs, [updater](src/updater.rs) | Preserve existing settings, rollback identity, undo records and signature validation. |

## Findings in priority order

### 1. Preserve an online review when a save cannot start

[stage_web](https://github.com/Bolkarr/GrooveTag/blob/5f212e451bbcf723d45bf34d439913544a1f55f3/src/web.rs#L1439) constructs a temporary App with tab 3 to call the shared planner. [web_window](https://github.com/Bolkarr/GrooveTag/blob/5f212e451bbcf723d45bf34d439913544a1f55f3/src/web.rs#L1600) takes the review and staged picture, replaces the main cover and tab, then calls [start_batch](https://github.com/Bolkarr/GrooveTag/blob/5f212e451bbcf723d45bf34d439913544a1f55f3/src/main.rs#L305). That method takes the jobs before validation and free-space checks. On error the caller restores the main tab and cover and displays a message, but the reviewed jobs and staged bytes have already left the web window. This can cost the user a review. It does not demonstrate damage to the originals.

Introduce a reviewed plan containing root, ordered jobs, cover and operation kind. Borrow it for validation and space checks. Transfer ownership only when a worker accepts it. Distinguish rejection before launch from failure after any write. If a source changed, preserve choices but require fresh validation and review. Never replay a partly completed batch automatically.

**Acceptance.** Force insufficient space and a changed source after a cover-only review. Check that no original changed, the main editor draft survives, and the web window keeps its choices. Retry after correcting the precondition and verify exactly one write per approved file. Include a checked file hidden by a filter.

### 2. Separate concurrency, backup policy and UI completion

[start_batch](https://github.com/Bolkarr/GrooveTag/blob/5f212e451bbcf723d45bf34d439913544a1f55f3/src/main.rs#L305) uses a cleanup flag to choose one or up to four workers, then applies the retain-originals setting separately. [poll_batch](https://github.com/Bolkarr/GrooveTag/blob/5f212e451bbcf723d45bf34d439913544a1f55f3/src/main.rs#L414) translates numeric progress values into rollback decisions, updates focus and selection, and decides when to discard backups. [cleanup_batch](https://github.com/Bolkarr/GrooveTag/blob/5f212e451bbcf723d45bf34d439913544a1f55f3/src/main.rs#L1359) checks every original before the first deletion. Each deletion rechecks stamps. This safeguard must survive extraction.

Introduce explicit worker limits and retention policy, typed per-file states and a terminal result listing verified, restored, failed and pending paths. First characterize current behavior. Ordinary batches run serially and keep originals. Web batches can run in parallel even when retention is enabled. Move completion decisions into a testable coordinator before changing any scheduling. Leave redraw and selection refresh in App.

**Acceptance.** Cover both retention settings, rollback enabled and disabled, late cancellation, worker disconnect, altered backup, failed cleanup and a successful multi-disc batch. A failed or stopped operation must skip automatic cleanup. Report partial cleanup separately from audio verification.

### 3. Remove synchronous verification from the single-file editor

[save_track](https://github.com/Bolkarr/GrooveTag/blob/5f212e451bbcf723d45bf34d439913544a1f55f3/src/editor.rs#L216) performs preflight, journaling, apply_progress, pending-marker completion and reread inline. A slow mount or full audio decode can stall navigation. It also has its own completion path, separate from the batch refresh.

After the coordinator exists, send one job with originals retained. Carry the next requested path rather than a row index across the asynchronous operation. Advance only after verified success and refresh. Keep the current track and edits visible on failure.

**Acceptance.** Test Save and Next under filtering and sorting, rapid repeated clicks, close during verification, failed saves and undo after restart.

### 4. Remove avoidable dependencies between unrelated tools

[Portable export](https://github.com/Bolkarr/GrooveTag/blob/5f212e451bbcf723d45bf34d439913544a1f55f3/src/convert/queue.rs#L135) and [album audit](https://github.com/Bolkarr/GrooveTag/blob/5f212e451bbcf723d45bf34d439913544a1f55f3/src/albums.rs#L835) call web::resize. The export queue and [ReplayGain](https://github.com/Bolkarr/GrooveTag/blob/5f212e451bbcf723d45bf34d439913544a1f55f3/src/gain.rs#L149) both address fields 73 and 74 directly. The metadata table has 82 positions. Reordering one can change the meaning of another feature's write.

Extract the existing image helper without changing encoding or limits. Give metadata slots named constants and test them against their IDs and labels before migrating callers. Preserve numeric positions and saved profiles. Keep the portable output staging path distinct from user-library edits.

**Acceptance.** Compare image dimensions, byte limits, no-upscale behavior, ReplayGain tags and unrelated metadata before and after the move.

### 5. Isolate persistent settings and long-running tasks

[Prefs](https://github.com/Bolkarr/GrooveTag/blob/5f212e451bbcf723d45bf34d439913544a1f55f3/src/browser.rs#L37) stores browser geometry alongside update identity, undo and export profiles. [on_exit](https://github.com/Bolkarr/GrooveTag/blob/5f212e451bbcf723d45bf34d439913544a1f55f3/src/main.rs#L850) transfers rollback and undo state into it. Changing how window preferences are saved can affect recovery. Extract the settings reader and writer with old-file fixtures before changing the serialized layout.

Keep task-specific cancellation rules. A scan may finish its current chunk, a write may need rollback, and an export may have already published verified files. Share status display only after defining those outcomes. Keep [GPU errors](https://github.com/Bolkarr/GrooveTag/blob/5f212e451bbcf723d45bf34d439913544a1f55f3/src/protection/gpu.rs#L22) visible through scan completion.

**Acceptance.** Load an older settings fixture, change only a column width, save and reopen. Compare undo, update identity, export profiles and history. Exercise cancellation for each task independently.

## Verification plan

Use separate commits for characterization tests, extraction and any intentional behavior change. Keep the [release checklist](TODO.md) and [contributor checks](CONTRIBUTING.md) current. Existing tests provide starting points, not coverage for all proposed failure cases.

| Change | Existing checks to retain |
|---|---|
| Online handoff | cover_only_album_batch_and_selected_fields, switching_editions_discards_cover_selection |
| Batch lifecycle | corrupt_file_stops_verified_batch, cleanup_checks_entire_batch_before_removing_originals, late_stop_retains_recovery_after_last_worker_finishes, rollback_preserves_original_and_recovery_map |
| Editor and browser | unchecked_and_sequential_edits, filtered_header_and_disc_mapping, embed_album_and_restart_undo |
| Shared helpers | resized_cover_keeps_aspect_and_never_upscales, restore_portable_export, reject_wrong_audio_preset_and_truncation |
| Recovery and updates | damaged_install_restores_original, rollback_lifecycle, restart_rechecks_image_and_passes_album_folder |

Before merging each extraction run the relevant tests and the full locked suite. Compare generated fixtures for unchanged PCM, intended metadata, unrelated fields, file paths and recovery records. Run the packaged F9 movement and resize check for UI changes. Use disposable copies for interruption and remote-storage tests. See [performance measurements](PERFORMANCE.md) for the existing benchmark and its limits.
