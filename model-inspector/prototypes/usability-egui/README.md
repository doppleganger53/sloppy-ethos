# egui backup comparison prototype

Run from this directory on Windows x64 with a Rust toolchain. The prototype uses
the Inspector's `ethos-model` decoder, eframe's OpenGL renderer and native file
dialogs. Its separate Cargo workspace keeps the dependency experiment out of the
desktop ZIP.

```powershell
cargo build --release --locked
cargo run --release --locked
```

1. Choose **Open current model…** (`Ctrl+O`) and select
   `../../fixtures/throttle-after.bin`.
2. Choose **Compare earlier backup…** (`Ctrl+B`) and select
   `../../fixtures/throttle-before.bin`.
3. Under **Differences**, read the earlier and current values for a throttle
   sensor. Press `Ctrl+F` and enter `6803` to see the four changed Application
   IDs together. Clear the filter to see the file CRC as well.
4. Narrow the window until each field displays its earlier and current values
   on separate lines. Use the scroll wheel or scrollbar to read the lower rows.

For repeated launches, pass the earlier backup first and the current model second,
matching the packaged Inspector's command line.

```powershell
cargo run --release --locked -- ../../fixtures/throttle-before.bin ../../fixtures/throttle-after.bin
cargo fmt --all -- --check
cargo test --release --locked --all-targets
```

The fixture test checks the change direction and error recovery when a file
cannot be opened. The [desktop usability study](../../docs/usability-146/README.md)
records the observed Windows keyboard behavior, accessibility tree, timing and
screenshots. Repair and dependency navigation were exercised in the packaged
Inspector.
