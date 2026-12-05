## What and why

<!-- What does this change, and why? Link an issue it closes, as "Closes #123". -->

## How to hear or see it

<!-- Where to listen or look: the parameter, the preset, the DAW and plugin format. For anything users
see, a screenshot, in English and German. -->

## Tried on

<!-- Where it ran: the DAW and its version (e.g. Bitwig 6, FL Studio 2025), VST3 or CLAP, the
system, the sample rate. For crashes or wrong sound, attach the host's log. -->

## Checklist

- [ ] `make check` passes (rustfmt, Clippy, docs, the dependencies of `cody-dsp`, `cody-model` and the plugins' cores, the tests with 100 % of lines and functions covered, cargo deny, zizmor), as CI runs it
- [ ] A fixed bug has a test that would catch it again; a new feature has tests that cover all of it
- [ ] Signal processing is defined in seconds and Hz, not samples, and tested at several sample rates
- [ ] A new parser of outside input has a fuzz target
- [ ] Changes users can notice are in `CHANGELOG.md` under `## [Unreleased]`, in the section they belong to (Added, Changed, Fixed or Removed), written for users, in English
- [ ] Every text users see is a typed text in the plugin's core, e.g. `cody-reverb-core` (or `cody-model`, if shared), in English and German
- [ ] `cody-dsp`, `cody-model` and the plugins' cores stay free of nice-plug, GUI and I/O; `cody-glue` and `cody-gui` know no plugin's core; a plugin's crate only translates
- [ ] Nothing in the audio thread allocates, locks or reads files
- [ ] The plugin IDs and parameter IDs are unchanged
- [ ] No `unsafe`; a new dependency is needed, maintained, in pure Rust where possible, and passes `cargo deny`
- [ ] The README and `docs/` still say how things work
