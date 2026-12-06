# Fuzzing

The fuzz targets feed random input to the code that reads what the plugins get from outside: preset files, the randomizer's locks and Cody Kick's curves in a plugin's saved state, and the WAV files of Cody Kick's punch.
Every parser of input from outside gets a target of its own.
They run with [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) and libFuzzer.

| Target | Input | Checks beyond not crashing |
|---|---|---|
| `preset_file` | The text of a preset file | A preset that is read has a name of at most 64 characters without control characters, every value in its parameter's range, and its JSON reads back as the same preset. |
| `saved_locks` | The JSON of the locks in the plugin's saved state | Locks that are read name each parameter at most once, and write and read back as the same locks. |
| `cut_preset_file` | The text of a preset file of Cody Cut | As `preset_file`. |
| `cut_saved_locks` | The JSON of the locks in Cody Cut's saved state | As `saved_locks`. |
| `kick_preset_file` | The text of a preset file of Cody Kick | As `preset_file`. |
| `kick_saved_locks` | The JSON of the locks in Cody Kick's saved state | As `saved_locks`. |
| `kick_saved_curves` | The JSON of the pitch and level curves in Cody Kick's saved state | Curves that are read are one for each of the kick's curves, each within its ranges, and save and read back as the same curves. |
| `kick_sample_file` | The bytes of a WAV file loaded as Cody Kick's punch | A sample that is read has at least one frame and at most two seconds of them, a rate from 8 to 384 kHz, and every frame finite and within full scale. |

## Running

The fuzz targets need a nightly toolchain and cargo-fuzz:

```sh
rustup toolchain install nightly
cargo install cargo-fuzz
```

Run each target for a minute, or for longer with `FUZZ_SECONDS`:

```sh
make fuzz
make fuzz FUZZ_SECONDS=600
```

Or run a single target until you stop it:

```sh
cd fuzz
cargo +nightly fuzz run preset_file -- -dict=cody-reverb.dict
```

[`cody-reverb.dict`](cody-reverb.dict) holds tokens of the input, the fields of a preset file, the IDs of the parameters and the chunks of a WAV file, which help libFuzzer find valid input.
The inputs it found go to `corpus/<target>`, and are used again in the next run.

## When a Target Fails

libFuzzer saves the input that made the target fail in `artifacts/<target>/`, and prints the command that runs the target with it again:

```sh
cargo +nightly fuzz run preset_file artifacts/preset_file/crash-<hash>
```

`cargo +nightly fuzz tmin preset_file artifacts/preset_file/crash-<hash>` shortens the input. Once the bug is fixed, add the input to the smoke test of the target in the crate's `src/fuzz.rs`, so it stays fixed.

## How It Works

- The functions the targets call are in each plugin's core, in [`crates/cody-reverb-core/src/fuzz.rs`](../crates/cody-reverb-core/src/fuzz.rs), [`crates/cody-cut-core/src/fuzz.rs`](../crates/cody-cut-core/src/fuzz.rs) and [`crates/cody-kick-core/src/fuzz.rs`](../crates/cody-kick-core/src/fuzz.rs), and run the shared checks of [`crates/cody-model/src/fuzz.rs`](../crates/cody-model/src/fuzz.rs). They are compiled with `--cfg fuzzing`, which cargo fuzz sets, and for the tests.
- `cargo test` runs each of these functions on a few inputs, as a smoke test that needs neither nightly nor cargo-fuzz.
- The fuzz crate has a workspace and a `Cargo.lock` of its own, so the workspace's `Cargo.lock` stays free of fuzzing dependencies.
- CI ([`.github/workflows/fuzz.yml`](../.github/workflows/fuzz.yml)) runs each target for 30 seconds on pull requests and for 15 minutes once a week. It can also be started by hand, with the time per target. If a target fails, the input is uploaded as the artifact `fuzz-artifacts`.

## Adding a Target

1. Add a function to the `src/fuzz.rs` of the plugin's core that feeds its input to the parser and checks what it can, with a smoke test.
2. Add `fuzz_targets/<target>.rs`, which calls it, like the others. The targets of a plugin other than Cody Reverb start with its short name, e.g. `cut_`.
3. Add a `[[bin]]` section for it to `Cargo.toml`, and a row to the table above.
