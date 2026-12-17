# GrooveTag roadmap

**Current public build — [1.5.0-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v1.5.0-rc.1)**

The 1.5 release candidate includes timed lyrics, read-only rule previews and changes to F9 positioning and AppImage rollback. The [changelog](CHANGELOG.md) covers every public prerelease since 0.3. The [checklist](TODO.md) tracks remaining tests and implementation work.

## Next decision — 1.5 stable readiness

Protecting the collection comes first. Proposed release checks, in priority order.

1. **Prove recovery.** Exercise a disposable multi-disc album on local storage and a Nextcloud mount. Interrupt parallel cover writes, disconnect storage and exhaust free space. Each file must have an identifiable outcome. A failed or partial batch must retain the originals needed for recovery.
2. **Check everyday workflows.** Verify folder selection with collapsed and filtered rows, cover-only imports, both comparison dividers, automatic refresh and F9 placement on offset monitors. Test the Wayland fallback separately.
3. **Test installation and rollback.** Check upgrades from 1.4, custom executable names, Restart now, crashes, clean exits and the second launch. Verify released checksums on clean Linux installations.
4. **Reconcile the source branches.** Review the outstanding [pull requests](https://github.com/Bolkarr/GrooveTag/pulls), resolve documentation overlaps and verify that a fresh default-branch build matches the intended release before advertising it as current.

## Proposed milestones after 1.5

These are suggested priorities. Version assignments and scope may change after testing and community feedback.

| Target | User outcome | Completion test |
|---|---|---|
| 1.6 — Multi-disc albums | Combine disc folders on demand and compare a partial collection with an online edition. Improve classical credits and work/movement tags. | A missing track on disc one leaves disc two correctly aligned. Ambiguous matches require review. Unselected credits survive a save. |
| 1.7 — Portable collections | Queue multiple verified exports, group ReplayGain by album, cancel analysis and improve cover selection and cropping. | Two albums produce independent gain values. Interrupted exports preserve sources and completed outputs. Reopening a resized image confirms the expected dimensions. |
| 1.8 — Lyrics and automation | Explore writable ID3 synchronized lyrics, saved searches and watched-folder suggestions. | A timestamp round trip preserves timing and plain lyrics. Folder events generate reviewable proposals without silently changing audio files. |

## Longer-term investigations

- Test additional format variants and hybrid WavPack detection. Require preservation fixtures and a safe refusal path before enabling new writes or conversions.
- Benchmark archive hashing, audit and fingerprint workers on local and network storage. Increase concurrency only where recovery remains reliable.
- Evaluate independent package signing, Flatpak permissions, export destinations without hard links and a documented scripting interface.
- Assess additional lyrics providers for licensing and availability. See the [feature review](FEATURE-REVIEW.md) for comparisons.

[GitHub issues](https://github.com/Bolkarr/GrooveTag/issues) · [Historical milestones](https://github.com/Bolkarr/GrooveTag/milestones) · [Contributing](CONTRIBUTING.md)
