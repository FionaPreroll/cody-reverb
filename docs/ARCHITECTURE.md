# Architecture

How Cody Reverb is built inside: its crates, its threads and the path of the signal. So far the plugin is its frame: an output level and a bypass. The reverb, the effects, the EQs and the window come next, in the crates described here.

## Crates

| Crate | Holds | Depends on |
|---|---|---|
| `crates/cody-reverb-core` | The logic as plain Rust: the texts (`i18n`) and the output level and bypass with their fades (`gain`). Later also the building blocks of the signal processing, the reverb, the effects, the EQs, the chain with its order, the parameter model and the presets. | No crate with plugin APIs, GUI or I/O; `make lint` checks it |
| `crates/cody-reverb` | The plugin: nih-plug, the parameters and the language of the system. Later also the window, the background thread for preset files, and the saved state. | `cody-reverb-core`, nih-plug, sys-locale |
| `xtask` | The bundler, `cargo xtask bundle cody-reverb --release`. Later also the offline rendering and the measurements of the sound. | nih-plug's xtask |

The core can be tested without a host, to 100 % of its lines and functions. The plugin crate only translates between nih-plug and the core.

## Threads

So far only the host's audio thread runs the plugin's code, in `process`: it never allocates, locks or reads files. Work that does, e.g. reading preset files, will run on a background thread of the plugin's own, as in AudioRef, and hand its results to the audio thread through lock-free queues.

## The signal

Stereo in, stereo out, with a latency of 0 samples:

1. The output level, from −24 to +12 dB, faded over 20 ms (`cody_reverb_core::gain::Engine`).
2. The bypass, faded over 20 ms to the unprocessed input.

The length of the fades is set in seconds and adapted to the sample rate when the host activates the plugin, so they take 20 ms at every rate. Both channels go through the same fades, sample by sample.

## Parameters

| ID | Name (English, German) | Range |
|---|---|---|
| `output` | Output, Ausgang | −24 to +12 dB, steps of 0.1 dB |
| `bypass` | Bypass, Umgehen | on, off; the host's bypass |

Parameter IDs never change, as hosts save projects by them; the names are in the system's language (`cody_reverb::system_lang`), and a project saved in one language opens in the other. The plugin's IDs, `CLAP_ID` and `VST3_CLASS_ID` in `crates/cody-reverb`, never change either.
