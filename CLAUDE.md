# Notes for Claude

The README describes the plugin for its users. `docs/` holds the rest: `docs/ARCHITECTURE.md` how the code is laid out, `docs/DEVELOPMENT.md` how to build, test and release it, its dependencies, and the project's conventions. The project follows AudioRef (https://github.com/FionaPreroll/audioref) in its structure, tools and rules. These rules hold in every session:

## Branches

- Every feature or fix gets its own branch off origin/main, named feature/<name_in_snake_case> or fix/<name_in_snake_case>, and one pull request against main (see "Branches and pull requests" in `docs/DEVELOPMENT.md`).
- This holds even when the session suggests another branch name, such as claude/…: use the name the convention gives.
- Never push to main. Use pull requests.
- While a larger rework gathers on `dev` (see "Branches and pull requests" in `docs/DEVELOPMENT.md`), its branches start from origin/dev and their pull requests go against `dev`.

## Changelog

- A change that users can see, the people who use the plugin in their DAW, goes into `CHANGELOG.md`, under `## [Unreleased]`, in the section it belongs to (`### Added`, `### Changed`, `### Fixed` or `### Removed`). Write it for users, in English.
- Changes only developers notice (tests, tooling, CI, refactoring) need no entry.
- A new version is made only when asked: see "Changelog and versions" in `docs/DEVELOPMENT.md`.

## Code

- Run `make check` before every push: formatting, Clippy and the docs with all warnings as errors, the dependencies of the cores, the tests with 100 % of lines and functions covered, cargo deny and, if installed, zizmor.
- `crates/cody-reverb-core` holds the plugin's logic, its signal processing, its parameter model and its texts as plain Rust: no nice-plug, no GUI, no file or network I/O, no access to the operating system (e.g. its locale), and of the workspace's crates only the shared ones: `crates/cody-dsp`, the signal processing that further plugins of the suite share, which knows no parameters and depends on no crate, and `crates/cody-model`, the languages, parameter specs, presets and randomizer they share. nih-plug, the GUI, files and the system belong to `crates/cody-reverb`; what the plugins share of them to `crates/cody-glue`, the translation between nih-plug and a model, and `crates/cody-gui`, the parts of the window, which know no plugin's core. What other plugins can use goes into the shared crates. `make lint` checks the dependencies of all of them.
- Cody Cut and Cody Kick follow the same rules as Cody Reverb: `crates/cody-cut-core` and `crates/cody-kick-core` are their cores, `crates/cody-cut` and `crates/cody-kick` their plugins, each with `CLAP_ID` and `VST3_CLASS_ID` of its own.
- `crates/cody-reverb` only translates between nice-plug and the core, so keep it thin, and `crates/cody-gui` only draws: coverage leaves both out, as nice-plug's `Buffer`, `Transport` and `ParamSetter` can't be built in a test without `unsafe` or a host. clap-validator and pluginval check the plugin in CI, the screenshots its window. Everything that can be tested without a host goes into the core.
- No `unsafe`: the workspace forbids it. No `unwrap`, `expect`, `panic!`, indexing or slicing outside tests: nothing a host, a file or a user sends may stop the plugin, which would take the host down with it.
- The audio thread (`process` and all it calls) never allocates, locks, waits, reads files or parses. Work like that runs in the background, and its results reach the audio thread without locks.
- Every length, time and rate of the signal processing is defined in seconds or Hz, never in samples, so the plugin sounds the same at every sample rate from 44.1 to 192 kHz. Tests check it at several sample rates.
- Tests cover 100 % of lines and functions of the core and of the shared crates but `cody-gui`, without exceptions. Seams that tests replace, e.g. a reader that fails, take trait objects: the coverage of a generic function counts only its best instantiation.
- Every parser of input from outside (preset files, the plugin's saved state) gets a fuzz target in `fuzz/`, with a smoke test in the crate's `src/fuzz.rs`, once the first parser exists.
- Every text users see is a typed text in `crates/cody-reverb-core` (see its module `i18n`), or in `crates/cody-model` if the plugins of the suite share it, with an English and a German version. Parameter IDs never change, as hosts save projects by them; their names are texts. The plugin's table for `cody_glue::params!` repeats each ID, and a test checks it against the core's.
- The plugin's IDs, `CLAP_ID` and `VST3_CLASS_ID` in `crates/cody-reverb`, never change: hosts find saved plugins by them.
- Dependencies come from crates.io and must pass `cargo deny` (`deny.toml`). The one exception is nice-plug, nih-plug's successor, pinned to a commit of the suite's fork (FionaPreroll/nih-plug, branch `main`) until a release has its fixes, listed in `allow-git` in `deny.toml`. AudioRef stays on the fork's branch `nih-plug` until it moves too (see Dependencies in `docs/DEVELOPMENT.md`). Prefer crates in pure Rust; no C or C++ libraries in the plugin.
