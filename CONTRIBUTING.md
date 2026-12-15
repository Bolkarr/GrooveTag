# Contributing to GrooveTag

Start with the [build instructions](README.md#running). Open a bug report or feature request for larger changes so we can discuss the workflow before implementation.

1. Fork the repository, clone your fork and create a focused branch with `git switch -c fix/short-description`.
2. Make one change and add a regression test where possible. Use generated audio in temporary directories. Keep personal music and downloaded artwork out of Git.
3. Run the checks below, commit your changes and push your branch to your fork.
4. Open a pull request against `main`. Include a before-and-after example and screenshots for interface changes.

```sh
cargo fmt --check
cargo build --locked
cargo test --locked
```

The tests use FFmpeg with Speex support. Live catalog tests are optional and described in the README. Only update Cargo.lock intentionally.

## Where to work

- `src/library.rs` handles file scanning, masks, backups, validation and undo.
- `src/online.rs` handles catalog and artwork requests.
- `src/main.rs` contains the desktop interface and batch planning.
- `src/tests.rs` exercises file operations and online lookups.

For changes that write audio files, verify that the preview matches the result, an occupied destination remains untouched and undo restores the original bytes. Never test a new write path on your only copy.

Contributions are licensed under GPL-3.0-or-later, the same terms as GrooveTag.
