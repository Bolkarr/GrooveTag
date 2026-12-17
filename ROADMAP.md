# GrooveTag roadmap

**Current public build — [1.8.0-rc.1](https://github.com/Bolkarr/GrooveTag/releases/tag/v1.8.0-rc.1)**

[Release history](CHANGELOG.md) · [Test checklist](TODO.md) · [Guide](GUIDE.md)

## Delivered in release candidates

| Milestone | Available | Boundary |
|---|---|---|
| 1.6 | Disc-folder grouping, F9 position matching, Classical editor | Conflicting disc information needs manual review. |
| 1.7 | Queued exports, grouped ReplayGain, artwork comparison and cropping | Queues last for one session. Cancellation waits for active measurements. |
| 1.8 | MP3 synchronized lyrics, saved filters, opt-in change detection | Only GrooveTag timing is replaceable. Watch proposes a reload and leaves files alone. |

## Next decision — stable readiness

Protecting the collection comes first. Proposed release checks, in priority order.

1. **Prove recovery.** Exercise a disposable multi-disc album on local storage and a Nextcloud mount. Interrupt parallel cover writes, disconnect storage and exhaust free space. Each file must have an identifiable outcome. A failed or partial batch must retain the originals needed for recovery.
2. **Check everyday workflows.** Verify folder selection with collapsed and filtered rows, cover-only imports, both comparison dividers, automatic refresh and F9 placement on offset monitors. Test the Wayland fallback separately.
3. **Test installation and rollback.** Check upgrades from 1.4, custom executable names, Restart now, crashes, clean exits and the second launch. Verify released checksums on clean Linux installations.
4. **Repeat regression checks on main.** RC 2 consolidated all 19 feature branches. Compare future tagged builds with the previous release and retain recovery, folder tree, cover-only and updater tests.

## Proposed follow-up

- Test real multi-disc compilations and portable player support for classical tags and Unicode synchronized lyrics.
- Preview ReplayGain group membership before analysis and save export queues across restarts.
- Review folder changes selectively without losing staged edits. Keep monitoring opt-in and read-only.

## Longer-term investigations

- Test additional format variants and hybrid WavPack detection. Require preservation fixtures and a safe refusal path before enabling new writes or conversions.
- Benchmark archive hashing, audit and fingerprint workers on local and network storage. Increase concurrency only where recovery remains reliable.
- Evaluate independent package signing, Flatpak permissions, export destinations without hard links and a documented scripting interface.
- Assess additional lyrics providers for licensing and availability. See the [feature review](FEATURE-REVIEW.md) for comparisons.

[GitHub issues](https://github.com/Bolkarr/GrooveTag/issues) · [Historical milestones](https://github.com/Bolkarr/GrooveTag/milestones) · [Contributing](CONTRIBUTING.md)
