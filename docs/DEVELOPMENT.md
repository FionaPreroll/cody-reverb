# Development

How to build, test and release Cody Reverb, Cody Cut and Cody Kick, their dependencies, and the conventions of the project. [ARCHITECTURE.md](ARCHITECTURE.md) describes the code. The project follows [AudioRef](https://github.com/FionaPreroll/audioref) in its structure, tools and rules.

## Getting started

Install Rust with [rustup](https://rustup.rs); Cody Reverb builds with the current stable Rust. On Linux, the plugin's window needs the libraries of X11, XCB and OpenGL: `utils/install-linux-deps.sh` installs them on Ubuntu and Debian, as CI does. The checks need some tools:

```sh
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov cargo-deny
pipx install zizmor   # optional: make check uses it if it is installed
```

The `Makefile` holds the commands that CI runs, e.g. `make test`, `make lint` and `make bundle`, with a list of all its targets at the top.
Before pushing, run everything a change must pass:

```sh
make check
```

It checks the formatting (`cargo fmt`), runs Clippy and builds the docs with all warnings as errors, checks that `cody-dsp`, `cody-model` and the plugins' cores (`cody-reverb-core`, `cody-cut-core`, `cody-kick-core`) depend on no crate with plugin APIs, GUI or I/O, and of the workspace's crates only on the shared ones, as `cody-glue` and `cody-gui` too, runs the tests with the coverage check, checks the dependencies, and audits the workflows if zizmor is installed.

## Building

```sh
make bundle
```

builds the plugins in release mode and writes `CodyReverb.vst3`, `CodyReverb.clap`, `CodyCut.vst3`, `CodyCut.clap`, `CodyKick.vst3` and `CodyKick.clap` to `target/bundled`, through nice-plug's bundler (`cargo xtask bundle -p cody-reverb -p cody-cut -p cody-kick --release`; `PLUGINS` in the `Makefile` lists them). In the hosts, they are called "Cody Reverb", "Cody Cut" and "Cody Kick". On macOS, `cargo xtask bundle-universal -p cody-reverb -p cody-cut -p cody-kick --release` writes one bundle each for Intel and Apple silicon, as CI does; it needs `rustup target add x86_64-apple-darwin aarch64-apple-darwin`. Copy the bundles where your DAW looks for plugins, see Installing in the README.

## Tests and coverage

`make coverage` runs the tests with [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) and fails if they cover less than 100 % of the lines or of the functions (`COVERAGE_MIN` in the `Makefile`).
It prints a summary per file, writes an HTML report with the covered lines to `target/llvm-cov/html` and an LCOV report to `target/llvm-cov/lcov.info`.

- Coverage leaves out the plugin crates, `crates/cody-reverb`, `crates/cody-cut` and `crates/cody-kick`, and `crates/cody-gui` and `xtask` (`COVERAGE_EXCLUDE` in the `Makefile`): a test can't build nice-plug's `Buffer` or `Transport` without `unsafe`, so it can't call `process`, nor its `ParamSetter` without a host, which the window needs; `xtask` hands over to nice-plug's bundler. The plugin crates stay a thin translation and `cody-gui` only draws; clap-validator and pluginval check the plugin in CI, the screenshots its window. Everything that can be tested without a host goes into the plugin's core, e.g. `cody-reverb-core`, or into `cody-dsp`, `cody-model` or `cody-glue` if other plugins can use it. `cody-glue` is covered too: its tests run its macro on a small plugin of their own.
- The coverage of a generic function is that of its best instantiation, not of all of them together. Functions that the tests need to call with other types, e.g. readers that fail, take trait objects (`&mut dyn Read`) instead.
- The signal processing is defined in seconds and Hz, not in samples, and its tests run at several sample rates, e.g. 44.1, 48, 96 and 192 kHz, so a dependence on the rate shows.

## Rendering and measuring

The sound is measured, not only listened to. `xtask` renders the reverb's response to an impulse and measures it, with the parameters given by their IDs and values in their units (see Parameters in [ARCHITECTURE.md](ARCHITECTURE.md#parameters)); the others keep their defaults, except the mix, which is 100 %, so the response is the reverb's only:

```sh
cargo xtask render target/ir.wav --rate 48000 --seconds 6 rev_time=4 rev_size=0.8
cargo xtask measure rev_bass=1 rev_damping=0
```

`render` writes a stereo WAV file of 32-bit floats. `measure` prints the reverberation time of each octave band from 125 Hz to 16 kHz and the level, at 44.1, 48, 96 and 192 kHz, by Schroeder's backward integration, with `cody_dsp::analysis`, as the tests in `crates/cody-reverb-core/tests/decay.rs` do. `tests/clicks.rs` checks that no parameter clicks when it jumps from one end of its range to the other.

`cargo xtask bench` processes noise through the whole engine, at the defaults and with every effect and EQ on, and prints the share of one core it takes at the four rates.

All of them run in release mode, which also shows the load: `time cargo xtask render target/ir.wav --seconds 60` processes a minute of audio at 48 kHz. On one core of a cloud development container it took 1.9 s, about 3 % of the core, and four times as long at 192 kHz.

## Fuzzing

Every parser of input from outside, so far the preset files, the locks in a plugin's saved state and the WAV files of Cody Kick's punch, has a fuzz target in `fuzz/`, a workspace of its own, run with cargo-fuzz and libFuzzer; [fuzz/README.md](../fuzz/README.md) describes the targets, how to run them and what to do when one fails. They need nightly Rust and cargo-fuzz:

```sh
rustup toolchain install nightly
cargo install cargo-fuzz
make fuzz
```

`make fuzz` runs each target for a minute, `make fuzz FUZZ_SECONDS=600` for ten. `cargo test` runs each target's function on a few inputs as a smoke test, without nightly.

## Screenshots

`make screenshots` takes pictures of the plugins' windows, in English and German, without a DAW and without a graphics card, as CI does in `screenshots.yml`, and writes them to `target/screenshots`: `en-main.png`, `de-main.png`, and those of Cody Reverb's details, EQ and about window, `en-cut-cuts.png`, `en-cut-effects.png` and `en-cut-about.png` of Cody Cut, and `en-kick-kick.png`, `en-kick-curve.png`, `en-kick-distortion.png` and `en-kick-about.png` of Cody Kick, with their German ones. It needs Linux and the tools from `utils/install-linux-deps.sh --screenshots`.

`utils/screenshots.sh` builds `screenshots/`, each plugin as a standalone program with nice-plug's host for standalone plugins, runs it on Xvfb, drawn by Mesa's software OpenGL, finds the window by the plugin's name, clicks through the tabs with xdotool and takes the pictures with ImageMagick. The window asks OpenGL for a framebuffer without sRGB, which Mesa offers under Xvfb too; egui turns the conversion off anyway (`crates/cody-gui/src/app.rs`). Where it clicks follows the header in `crates/cody-gui/src/window.rs` and the names of the tabs: move the points in the script when they change.

## Dependencies

- **nice-plug from the suite's fork:** nih-plug's upstream is in maintenance mode; its community carries it on as [nice-plug](https://codeberg.org/RustAudio/nice-plug), which is on crates.io. Cody Reverb uses the suite's fork of it, [FionaPreroll/nih-plug](https://github.com/FionaPreroll/nih-plug), branch `main`, pinned in `Cargo.toml`: nice-plug with four fixes and an addition on top, until a release of nice-plug has them. VST3 hands the plugin the process mode the host just set, not the one before, the standalone wrapper holds itself weakly in the `AsyncExecutor`, as the CLAP and VST3 wrappers already do, and egui's `ParamSlider` makes each press on it one gesture for the host, from the button going down to it going up, also after a click, where it used to leave the gesture open, and CLAP texts that don't fit their buffer, e.g. Cody Reverb's effect orders, are cut at a whole character, never in the middle of an arrow. A window can tell the host that the plugin's state changed beyond its parameters, with `GuiContext::mark_state_dirty` (CLAP's `clap_host_state::mark_dirty`, VST3's `IComponentHandler2::setDirty`), so the host asks to save the project: Cody Kick's curves are no parameters and need it. nice-plug already has the other fixes of the fork's earlier state, which was based on nih-plug. The fork's branch `nih-plug` keeps that earlier state, as older versions of the suite and of AudioRef pin commits of it. [AudioRef](https://github.com/FionaPreroll/audioref) has moved to the fork's `main` as well. Like AudioRef, the suite turns on nice-plug's feature `unsafe_flush_denormals`: while a plugin processes, the processor flushes denormal results to zero (flush-to-zero on x86 and Apple silicon), as nih-plug always did, so the plugins sound the same bit for bit as on nih-plug, and long tails don't slow the processor down with denormal numbers. nice-plug calls the feature unsafe because Rust doesn't define what changing the processor's floating-point mode does to compiled code; at worst, nice-plug says, that would change the sound, not threaten memory safety. The signal processing doesn't rely on it: `cody_dsp::flush` keeps the states of filters, delays and envelopes free of denormals on every processor, also in the tests and in `cargo xtask render`, which run without nice-plug. `deny.toml` allows exactly the fork as a source from git: nice-plug takes its bindings and baseview and egui-baseview for the window from crates.io.
- **GPLv3:** nice-plug is ISC, its VST3 bindings ([vst3](https://github.com/coupler-rs/vst3-rs)) are MIT or Apache-2.0, as Steinberg's VST3 SDK has been MIT since version 3.8. No dependency requires the GPL anymore; Cody Reverb stays GPL-3.0-only, as AudioRef.
- **serde and serde_json** read and write the presets and the locks, as in AudioRef. **rfd** shows the system's dialog for preset files, through the desktop portal on Linux, so the plugin links no GTK; **dispatch2** queues it on macOS's main thread, as in AudioRef.
- **egui** comes in the version nice-plug-egui uses, which doesn't re-export it, with its fonts (`default_fonts`), which neither turns on by default. They come under the Ubuntu Font Licence and the SIL Open Font License, which `deny.toml` allows for them only.
- **hound** decodes the WAV files of Cody Kick's punch from their bytes, in `cody-kick-core`, in pure Rust; the plugin reads the file, the core does no I/O. In `xtask`, it writes the rendered WAV files, and [anyhow](https://crates.io/crates/anyhow) carries the errors of the tasks, as in nice-plug's xtask; anyhow isn't part of the plugins.
- **crossbeam-queue:** Cody Kick hands its samples to the audio thread and back through crossbeam's `ArrayQueue`, a bounded queue without locks whose push and pop don't allocate. nice-plug depends on it already, so it adds no crate.
- **baseview 0.4.2** drops, on macOS, the requests to draw again at once that egui makes while a frame is drawn (RustAudio/baseview#372), so menus and animations waited for the next movement of the mouse. Its master fixes it (#373), but no release has the fix yet: until one does, `crates/cody-gui/src/app.rs` passes those requests on to egui-baseview's repaint notifier as well. Once egui-baseview takes a baseview with the fix, that workaround can go.
- **Pure Rust:** the plugin links no C or C++ libraries. Tools only for development may, e.g. libFuzzer for the fuzz targets.

[cargo-deny](https://github.com/EmbarkStudios/cargo-deny) checks the dependencies for known vulnerabilities, unmaintained crates, licenses that don't go with the GPL, and sources other than crates.io and the fork, as configured in `deny.toml`:

```sh
make deny
```

Dependabot doesn't move nice-plug, which is pinned to a git commit. To take in new commits of the fork, set the `rev`s in `Cargo.toml` and `screenshots/Cargo.toml` to the new commit, run `cargo update -p nice-plug`, and let CI check the bundles with clap-validator and pluginval and the window with the screenshots. Once a release of nice-plug has the fork's fixes, the plugins can take it from crates.io instead.

## CI

| Workflow | Runs on | Checks |
|---|---|---|
| `lint.yml` | pull requests, `main` | rustfmt, Clippy, rustdoc and the dependencies of the shared crates and the core, with a pinned Rust version, so new lints don't break unrelated changes |
| `rust-build.yml` | pull requests, `main` | the debug build |
| `rust-test.yml` | pull requests, `main` | the tests |
| `coverage.yml` | pull requests, `main` | 100 % of lines and functions of the core and of the shared crates but `cody-gui`; the summary is on the run's page, the reports are an artifact and go to Codecov |
| `deny.yml`, `audit.yml` | pull requests, `main`, weekly | the dependencies, with cargo-deny and cargo-audit |
| `codeql.yml` | pull requests, `main`, weekly | CodeQL's analysis of the Rust code and of the workflows |
| `zizmor.yml` | pull requests, `main`, weekly | the workflows, with zizmor: e.g. template injection, permissions, known vulnerable actions |
| `fuzz.yml` | pull requests, weekly | each fuzz target, for 30 seconds on pull requests and 15 minutes once a week; the input of a failure is an artifact |
| `screenshots.yml` | pull requests, `main` | the window opens, drawn on Xvfb, in English and German; the pictures are an artifact of the run, see [Screenshots](#screenshots) |
| `release.yml` | pull requests, `main`, version tags | the tests and the VST3 and CLAP bundles on Windows, macOS (universal, signed ad hoc) and Linux, the CLAP bundles checked with clap-validator, the VST3 bundles with pluginval at strictness 10, packed in one archive per plugin and system, e.g. `cody-cut-windows-x86_64.zip`, and one with all plugins per system, e.g. `cody-sound-suite-windows-x86_64.zip`; publishes them, see [Snapshots and releases](#snapshots-and-releases) |

clap-validator and pluginval are pinned in `release.yml` (pluginval's archives by their SHA-256), as Dependabot doesn't update them. clap-validator runs all its tests.
Dependabot proposes updates of the crates and the GitHub Actions once a week, each kind in one pull request, and only for versions at least a week old.
All GitHub Actions are pinned to the SHA of their commit, and no workflow gets more permissions than it needs.

Settings of the repository that the workflows rely on, made once by an admin:

- **Rulesets** (Settings → Rules → Rulesets): a ruleset for `main` that requires a pull request and the checks above.
- **Codecov:** the [Codecov app](https://github.com/apps/codecov) installed for the repository, and the repository activated on codecov.io; until then, only the upload fails, not the check.
- **Release immutability** (Settings → General → Releases) must stay off: the pre-release `snapshot` takes the files of each new commit on `main`.

## Snapshots and releases

`release.yml` packs the bundles of each system twice: one archive per plugin, e.g. `cody-cut-windows-x86_64.zip` with `CodyCut.vst3` and `CodyCut.clap`, and one with all plugins, e.g. `cody-sound-suite-windows-x86_64.zip`, each with the README, the changelog and the license. It publishes all of them, twelve archives, together on GitHub's releases page:

- **The snapshot:** for each commit on `main`, they replace the files of the pre-release [`snapshot`](https://github.com/FionaPreroll/cody-sound-suite/releases/tag/snapshot), whose tag moves to that commit. A re-run of an older commit's run publishes nothing once `main` has moved on.
- **Releases of the suite:** a version tag, e.g. `v0.1.0`, publishes them as the release "Cody Sound Suite 0.1.0", see [Changelog and versions](#changelog-and-versions). The plugins share one version and one changelog.

Each has the archives' checksums in `SHA256SUMS` and an attestation of their build provenance, which `gh attestation verify` checks. A new plugin gets its archive, and a place in the one with all plugins, by an entry in `PLUGINS` in `release.yml`.

## Branches and pull requests

- Every feature or fix gets its own branch off `origin/main`, named `feature/<name_in_snake_case>` or `fix/<name_in_snake_case>`, for example `feature/fdn_reverb` or `fix/bypass_click`, and one pull request against `main`. One feature or fix a branch keeps a pull request easy to review and to take back.
- Nobody pushes to `main`: changes reach it by pull request only.
- A larger rework that takes several pull requests, such as splitting the code into crates for more plugins, gathers on the branch `dev`: its pull requests go against `dev` instead of `main`, and `dev` reaches `main` in one pull request once it is done. CI runs on pull requests against `dev` as against `main`.
- A pull request starts from `.github/pull_request_template.md`: what changes and why, how to hear or see it, where it was tried, and a checklist of the project's rules.
- CI runs on every pull request against `main` or `dev` (see above); it must pass before the pull request is merged.

## Changelog and versions

`CHANGELOG.md` follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); changes users can notice go under `## [Unreleased]`, in English. Changes only developers notice, e.g. of tests, tooling or CI, need no entry.
A version is made only when asked, as described below. Versions follow [Semantic Versioning](https://semver.org/).

To release a version, e.g. 0.1.0:

1. On a branch `feature/release_0_1_0`, run `make version VERSION=0.1.0`. It sets the version in `Cargo.toml` and `Cargo.lock`, and turns `## [Unreleased]` into `## [0.1.0] - <today>` with a new, empty `## [Unreleased]` above.
2. Describe the version in a sentence at the start of its section, and merge the pull request.
3. Tag the merge commit on `main` and push the tag: `git tag v0.1.0 && git push origin v0.1.0`.
4. `release.yml` checks that the tag matches the version and is on `main`, builds the bundles, and publishes the release of the suite with the archives of all plugins and the version's section of the changelog as notes. A version with a suffix, e.g. `1.0.0-rc.1`, becomes a pre-release.
