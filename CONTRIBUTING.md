# Contributing to GrooveTag

Check the [roadmap](ROADMAP.md), [open tasks](TODO.md) and [pull requests](https://github.com/Bolkarr/GrooveTag/pulls) before starting. Report unexpected behavior with a small reproducible example.

## Choose the source

The public 2.8.1 RC source is tagged `v2.8.1-rc.1`. Start contributions from `main` in your fork and target `main` in pull requests. Follow the [build instructions](README.md#running) to reproduce the tagged release.

## Run checks

Install FFmpeg with libspeex for local tests. The second command also queries live catalogs and can fail during throttling or outages.

    cargo test --locked
    cargo test --locked live -- --ignored --nocapture

Also run `cargo fmt --check` and `cargo build --locked`. Keep Cargo.lock changes intentional. For optional playback coverage set `TEST_FFPLAY=1` and `SDL_AUDIODRIVER=dummy`. Use generated fixtures in disposable directories. Redact credentials, private paths and metadata from reports.

See [performance checks](PERFORMANCE.md) for the generated library benchmark. Run it separately from live provider and updater tests.

## Reproduce the 2.8 analysis checks

    cargo test --locked protection
    VK_DRIVER_FILES=/nonexistent VK_ICD_FILENAMES=/nonexistent cargo test --locked missing_driver_fallback -- --ignored
    cargo test --locked vulkan_fft -- --ignored

The last test needs a Vulkan ICD and accepts software Vulkan. The desktop scanner skips software adapters. For a manual fallback check, start GrooveTag with the missing-driver environment above, enable Spectra, leave CPU only unchecked and scan a disposable 44.1 kHz FLAC album. Confirm the error remains visible and the hashes match a CPU-only scan.

The live updater test returns early without GROOVETAG_OLD_TEST_IMAGE. Set it to a disposable older AppImage and check the installed version printed by the test before counting an upgrade as verified.

Read the [architecture review](ARCHITECTURE.md) before changing save, recovery or settings behavior.

## Source map

- Spectral sampling and fallback — `src/protection/spectrum.rs`, `src/protection/gpu.rs` and `src/protection/fft.wgsl`.
- Cover ranking and CD checks — `src/albums.rs` and `src/albums/disc.rs`.

- Library and verification — `src/library.rs`, `src/library/`, `src/media.rs` and `src/tests.rs`.
- Desktop and editors — `src/main.rs`, `src/browser.rs`, `src/editor.rs` and `src/web.rs`.
- Providers and matching — `src/online.rs`, `src/discogs.rs`, `src/matching.rs`, `src/recognition.rs` and `src/lyrics.rs`.
- Collection tools — `src/archive.rs`, `src/protection.rs`, `src/convert.rs` and `src/gain.rs`.
- Distribution — `src/updater.rs`, `packaging/` and `.github/workflows/`.

## Review expectations

1. Include a regression test or explain manual coverage. For UI changes record screen scale, desktop session and before/after behavior.
2. Check the exact preview scope with hidden and collapsed files. Exercise destination collisions, failure and interruption. Confirm audio identity and persisted fields independently.
3. Verify byte-for-byte Undo where supported. For successful online and To files writes, check that only batch-owned recovery data disappears. Test partial failure separately.
4. Update the guide, reference, checklist and changelog as applicable. The desktop app embeds GUIDE.md at build time. Use short paragraphs and level-two headings for the offline reader.

Contributions use GPL-3.0-or-later.

## Packaging

To package a local build, install libxkbcommon-x11-0 and squashfs-tools with zstd support and run `packaging/appimage.sh` from the repository root. It checks the AppImage runtime against a pinned digest before packaging. If the upstream continuous asset changes, supply a matching local file via `APPIMAGE_RUNTIME` or review the upstream release and update the digest. The AppImage and checksum appear in `dist/`. The output inherits the build host’s glibc requirements.

Create a draft release matching the Cargo version, for example `v2.8.1-rc.1`, then push that version tag at the reviewed commit. The Release AppImage workflow builds an optimized Linux executable and checks that the packaged window opens under Xvfb. A separate job attaches the packages and checksums to the draft. Compare the logged SHA-256 with the uploaded asset before publishing.

For the older glibc target, install ziglang 0.13.0 in a Python virtual environment on x86-64 Debian or Ubuntu. Run `cargo rustc --locked --release -- -C linker="$PWD/packaging/link-linux.sh"` and then `packaging/appimage.sh`. The latter requires squashfs-tools with zstd support and curl.

Release automation requires GitHub OIDC for keyless signing. Verify all three Sigstore bundles against the exact workflow tag before publishing. Update the verifier digest and size in Rust and the workflow together when upgrading Cosign.

Run `cargo test --locked reference_checksums` for offline CD validation. The ignored live_cd_catalogs test uses a public disc layout and published checksum values to test service responses. A separate known-rip test is still needed.
