# Architecture

How the plugins of the suite are built inside: their crates, their threads, the path of the signal and the window. [Cody Cut](#cody-cut), the breakbeat cutter, and [Cody Kick](#cody-kick), the kick drum synthesizer, have sections of their own at the end. So far Cody Reverb is the reverb with its pre-delay, echoes and ducking, four effects in an order of the user's choice, an EQ before and after them, dry/wet, wet level, output level and bypass, a window for all of it, and presets with a randomizer.

## Crates

| Crate | Holds | Depends on |
|---|---|---|
| `crates/cody-dsp` | The signal processing that the plugins of the suite share, as plain Rust: the building blocks (`delay`, `filter`, `biquad`, `halfband`, `hadamard`, `lfo`, `smooth`, `envelope`), a recording of the last seconds read at any position (`record`), the FFT (`fft`), an onset detector after SuperFlux (`onset`), an oscillator with antialiased waves after the polyBLEP and polyBLAMP (`osc`), curves of segments with bends, e.g. for envelopes, also held in place with up to 32 points, which the audio thread keeps without allocating and a window inserts points into and removes them from (`curve`), the host's tempo, position and notes (`time`), levels and ramps (`gain`), the four effects with their switch (`effects`), the EQ (`eq`) and the measurements of the sound (`analysis`). It knows no parameters: each block takes settings in seconds, Hz and dB. | nothing |
| `crates/cody-model` | What the plugins of the suite share beyond their signal processing, as plain Rust: the languages and the texts they share (`i18n`), the specs of parameters with their units and how their values read as text (`spec`), the presets as JSON files (`preset`), the randomizer with its locks (`random`), a plugin's curves beside its parameters, e.g. a kick's pitch and level, with their specs, their saved form and a lock-free store that hands them from the window to the audio thread (`curve`), and the checks of their fuzz targets (`fuzz`). Presets and randomizer work on a plugin's parameters and curves by their indices, through the trait `model::Model`, which each core implements once. | `cody-dsp`, serde, serde_json |
| `crates/cody-reverb-core` | The logic as plain Rust: the reverb (`reverb`), the settings of the effects and the EQs from the parameters (`effects`, `eq`), the chain with its order (`chain`), the processing of the plugin (`engine`), the specs of its parameters (`params`), its texts (`i18n`), what the about window lists (`about`), its model for the shared code (`model`), its presets and their format (`preset`, `factory`), the ranges of its randomizer and its locks (`random`), the entry points of the fuzz targets (`fuzz`) and the reverb's impulse response (`analysis`). | `cody-dsp`, `cody-model`; serde and serde_json, for the locks; no crate with plugin APIs, GUI or I/O, `make lint` checks it |
| `crates/cody-cut-core` | The logic of Cody Cut, a breakbeat cutter, as plain Rust: the plan of the cuts of a phrase from the settings, the seed and the phrase's number, in three styles after Nick Collins' `BBCut`, with the effects of each cut (`plan`), the processing, which records the input and plays the cuts of the plan in time with the host, the keys that cut, roll and reverse by MIDI, and the snapping of cuts to the transients the onset detector finds (`engine`), the blocks of the cut plan that the window draws (`view`), the specs of its parameters (`params`), its texts (`i18n`), what the about window lists (`about`), its model for the shared code (`model`), its factory presets (`factory`), the ranges of its randomizer and its locks (`random`) and the entry points of the fuzz targets (`fuzz`). | `cody-dsp`, `cody-model`; serde and serde_json, for the locks; no crate with plugin APIs, GUI or I/O, `make lint` checks it |
| `crates/cody-kick-core` | The logic of Cody Kick, a kick drum synthesizer, as plain Rust: the kick, struck by MIDI notes, with its pitch along a curve into a tail in the key struck, its level along a second curve, its punch, up to four stages of distortion and a reverse bass that swells into the next beat in the host's tempo (`engine`), the specs of its parameters and its two curves (`params`), its texts (`i18n`), what the about window lists (`about`), its model for the shared code (`model`), its factory presets (`factory`), the ranges of its randomizer, its random curves and its locks (`random`), the samples of the punch, decoded from the bytes of WAV files (`sample`), and the entry points of the fuzz targets (`fuzz`). | `cody-dsp`, `cody-model`; serde and serde_json, for the locks; hound, for the samples; no crate with plugin APIs, GUI or I/O, `make lint` checks it |
| `crates/cody-glue` | The translation between nice-plug and a plugin's model that the plugins of the suite share: the macro `params!`, which makes a plugin's host parameters from its parameter table, with the IDs nice-plug's `#[derive(Params)]` reads, the size of the window, the locks, the name of the last preset and further fields of the plugin's own, which the project saves but for the size, and the functions that read them by the core's parameters; the store of the plugin's curves, which the project saves as well (`Curves`); nice-plug's parameters for the specs of `cody-model` (`HostParam`); what the window needs of them (`Host`); where the host's transport stands, which the audio thread leaves for the window (`Playhead`); and the language of the system (`system_lang`). | `cody-dsp`, `cody-model`, nice-plug, nice-plug-egui, sys-locale; no plugin's core, `make lint` checks it |
| `crates/cody-gui` | The parts of the window that the plugins of the suite share, with egui: the window itself for nice-plug's adapter, which sets the look when it opens (`app`), the look (`theme`), the frame with the header, the tabs, the presets and the about window (`window`), the presets with the dialog for their files and for the files a plugin loads (`presets`, `browse`), the about window (`about`), the rows and cards of parameters with their locks and the curves of EQs (`widgets`), and an editor of a plugin's curves, which drags, adds and removes their points by the mouse and shows them in a table (`curve_editor`). A plugin hands over its parameters and curves by their indices in its model, through the trait `Host` of `cody-glue`, and draws its tabs itself. | `cody-dsp`, `cody-glue`, `cody-model`, nice-plug, nice-plug-egui, egui, rfd; dispatch2 on macOS; no plugin's core, `make lint` checks it |
| `crates/cody-reverb` | The plugin: nice-plug, the table of the host parameters, from which `cody_glue::params!` makes them, and the tabs of the window (`editor`) in the frame of `cody-gui`. | `cody-reverb-core`, `cody-glue`, `cody-gui`, nice-plug, egui |
| `crates/cody-cut` | Cody Cut as a plugin: nice-plug, the table of its host parameters, the host's transport and notes for the core, and the tabs of the window with the cut plan (`editor`) in the frame of `cody-gui`. | `cody-cut-core`, `cody-dsp`, `cody-glue`, `cody-gui`, nice-plug, egui |
| `crates/cody-kick` | Cody Kick as a plugin: nice-plug, the table of its host parameters, the host's tempo and notes for the core, the curves for the engine, the samples of the punch on their way from their files to the audio thread and back (`sample`), and the tabs of the window with the pitch and level curves (`editor`) in the frame of `cody-gui`. | `cody-kick-core`, `cody-dsp`, `cody-glue`, `cody-gui`, nice-plug, egui, crossbeam-queue |
| `xtask` | The bundler, `cargo xtask bundle -p cody-reverb -p cody-cut -p cody-kick --release`, and the offline rendering, measuring and benchmarking of the sound, `cargo xtask render`, `measure` and `bench`, see [DEVELOPMENT.md](DEVELOPMENT.md#rendering-and-measuring). | nice-plug's xtask, `cody-reverb-core`, `cody-dsp`, hound, anyhow |

`cody-dsp`, `cody-model`, `cody-glue` and the cores can be tested without a host, to 100 % of their lines and functions. The plugin crates only translate between nice-plug and their core. Further plugins of the suite get a core and a plugin crate of their own and share `cody-dsp`, `cody-model`, `cody-glue` and `cody-gui`; a core depends, of the workspace's crates, only on the shared ones, never on another plugin's core.

`fuzz/` is a workspace of its own with the fuzz targets, see [fuzz/README.md](../fuzz/README.md). `screenshots/` is one too: the plugins as standalone programs, with nice-plug's host for standalone plugins, so CI can take pictures of the window without a DAW, see [DEVELOPMENT.md](DEVELOPMENT.md#screenshots).

## Threads

So far only the host's threads run the plugin's code. The audio thread runs `process`, which never allocates, locks or reads files: the engine's delay lines are allocated when the host activates the plugin, for its sample rate, in `activate`. The window runs on the host's GUI thread and only reads and sets parameters, through nice-plug, which hands their values to the audio thread without locks. The dialog for preset files runs on a thread of its own on Windows and Linux, which also reads or writes the file, and on macOS on the main thread once the window's frame is over, as macOS shows dialogs only there (`crates/cody-gui/src/browse.rs`, after AudioRef's); the window takes the outcome through a mutex in each frame. Nothing of it reaches the audio thread but the parameters, and Cody Kick's curves: the window writes them into a `cody_model::curve::Store`, each curve a fixed number of atomics behind a sequence number, and the audio thread copies a curve at the start of a block only if its number moved and stayed while it read, so neither side locks, waits or allocates. Cody Cut's audio thread leaves where the host's transport stood at the end of each block in a `cody_glue::Playhead`, two atomics, which its window reads without locks to draw the playhead. Cody Kick loads the samples of its punch where the file dialog runs, on its thread on Windows and Linux and on the main thread on macOS, which reads and decodes the file and hands the sample to the audio thread through a lock-free queue (crossbeam's `ArrayQueue`); the audio thread puts it into the engine at the start of a block and the sample before into a second queue, which the next load empties, so the audio thread neither allocates nor frees (`crates/cody-kick/src/sample.rs`). When the plugin starts, e.g. after the host restored a project, it loads the sample the project names, outside the audio thread. No plugin uses nice-plug's background thread through its `AsyncExecutor`: the file dialog's thread is there anyway. In nih-plug, a window that kept the executor held the wrapper of the plugin, which holds the window, so neither was ever freed, and a host on Windows crashed when it then unloaded the library; the suite's fork of nice-plug holds the wrapper weakly, see Dependencies in [DEVELOPMENT.md](DEVELOPMENT.md#dependencies).

## The signal

Stereo in, stereo out, with a latency of 0 samples. The engine (`cody_reverb_core::engine::Engine`) sends the input two ways, dry and through the wet path, and mixes them by the dry/wet, linearly, as the wet path holds the dry signal too, e.g. in the reverb's own mix; then the output level, with the bypass faded around all of it:

```text
in ─┬─ pre-EQ ─ chain: reverb, degrade, flanger, chorus, distortion, in their order ─ post-EQ ─ wet level ─┬─ dry/wet ─ level ─ bypass ─ out
    └────────────────────────────────────────────── dry ─────────────────────────────────────────────────┘
```

The reverb inside the chain:

```text
in ─┬─ pre-delay ─┬─ diffuser ─ (freeze) ─ network ─┬─ + ─ width ─ ducking ─ wet ─┬─ out
    │             └──────────── echo mix ───────────│──┘                          │
    └──────────────────────────────── dry ──────────┴───────────────────────────────┘
```

1. **Pre-delay** (`reverb::predelay`): 0 to 1000 ms without lookahead. A new time doesn't move the read position, which would bend the pitch, but cross-fades from the old to the new one over 30 ms. Its output can feed back, up to 0.95, through a lowpass at 8 kHz, a highpass at 100 Hz and a soft saturation (tanh), so each echo is darker and thinner than the one before.
2. **Diffuser** (`reverb::diffuser`): four Schroeder allpasses per channel in series, 4 to 14 ms long times the square root of the size, with a gain of up to 0.75 set by the diffusion. Their lines are read through a first-order Thiran allpass, which keeps every frequency at its level.
3. **Feedback delay network** (`reverb::fdn`): 16 delay lines of 12 to 90 ms at size 1, spread exponentially, times a size factor from 0.3 to 2.5. The even lines take the left input and feed the left output, the odd ones the right, with alternating signs. Their outputs are mixed by slowly turning rotations of pairs of lines and the normalized Hadamard matrix as a fast Walsh–Hadamard transform: both orthogonal, so the loop loses energy only where its filters say so.
   - **Decay per band:** each line has an attenuation filter after the first stage of the two-stage design of Välimäki, Prawda and Schlecht (IEEE SPL 31, 2024): a broadband gain for the middle band, and second-order low and high shelves at the two crossovers (TPT state-variable filters after Simper). Each band loses −60 · L / T60 dB per pass through a line of L seconds (Jot), so it decays by 60 dB in its T60, whatever the lengths and the sample rate. A DC blocker at 5 Hz keeps offsets out of the loop.
   - **Modulation:** each line's length drifts with a smooth random LFO of its own, up to 2 ms deep. The lines are read with an 8-point windowed sinc (Kaiser window), scaled so it never gains: a cubic interpolation would lose high frequencies in each pass, more at 44.1 kHz than at 192 kHz.
   - **Freeze:** moves each band's loss per pass to 0.00087 dB and closes the network's input, both smoothed, so freezing fades in.
   - The output is scaled with the square root of the size, so the level depends on the time, not the size.
4. **Echo mix, width:** the pre-delay's output, with its echoes, can be added to the reverb; the width scales the side signal of the result, from 0 (mono) to 2.
5. **Ducking:** a peak detector on the input with an attack of 5 ms and the release set, a threshold, a ratio of 2:1 with a soft knee of 6 dB, and the most it may lower the reverb. It acts on the wet signal only.
6. **Mix:** dry and wet at equal power, `cos` and `sin` of the mix times 90°.
7. **Output level and bypass** (`engine`, with `cody_dsp::gain`): the level from −24 to +12 dB, and the bypass to the unprocessed input, each faded over 20 ms.

### Effects, EQs and the chain

Each effect (`effects`) has its own mix and a switch that fades over 20 ms; once off, it passes the signal through and costs almost nothing, but the flanger's loop and the chorus's lines take in the signal on, so switching them on doesn't start with silence, which would click once the delayed signal arrives.

- **Degrade:** holds the signal at a sample rate from 500 Hz to 48 kHz, without a filter, so it aliases as old samplers do, and rounds it to 2 to 24 bits. What folds back depends on the host's rate, so degrade sounds a little brighter at 192 kHz than at 44.1 kHz, the one part of the plugin that does.
- **Flanger:** a delay from 0.3 ms that sweeps by up to 5 ms with a sine, fed back from −95 to 95 %, the right channel a quarter of a period ahead.
- **Chorus:** three voices per channel, delays of 12 to 23 ms that sines move by up to 10 ms, other delays and phases on the right.
- **Distortion:** a shape from soft (tanh) to hard (clipping) at four times the sample rate, through two doublings by polyphase IIR halfbands after HIIR (8 coefficients for the outer, 4 for the inner doubling, about 100 dB each), with first-order antiderivative antialiasing (Parker, Zavalishin and Le Bivic, DAFx 2016; Bilbao et al., IEEE SPL 2017). A highpass before and a lowpass after it, f64 state-variable filters; dry and wet are mixed at four times the rate, with the same half-sample delay. The output is lowered by half the drive in dB.
- **EQs** (`eq`), before and after the effects: a low cut and a high cut (12 dB per octave, Butterworth) and a bass and a treble shelf, matched biquads after Vicanek (2016), as in AudioRef, so they keep their shape up to half the sample rate at every rate. They run as TPT state-variable filters with the same response, whose coefficients follow from the biquad's, as the direct forms click while their coefficients move. At the ends of their ranges the cuts are off and fade out over the last third of an octave before, through the filters' output weights, whose state runs on.
- **Chain** (`chain`): the reverb and the four effects in one of the 120 orders, a parameter that holds the order's index (its Lehmer code). A new order fades the chain's output to its input over 10 ms, switches, and fades back.

Every length, time and rate is set in seconds or Hz and converted with the sample rate, so the reverb sounds the same at every rate from 44.1 to 192 kHz; `tests/decay.rs` checks the reverberation time of each octave band at 44.1, 48, 96 and 192 kHz.

### Smoothing

No parameter clicks when it jumps from one end of its range to the other (`tests/clicks.rs`):

- The mix, the width, the echo mix, the size and the input of the network are smoothed sample by sample, the size by two smoothers in series (`cody_dsp::smooth::Glide`), so its change, which bends the pitch while the lines grow or shrink, starts without a kink; so are the depths of the flanger and the chorus.
- The decay, the diffusion, the modulation depth, the echo feedback, the ducking, the EQs and the distortion's filters are smoothed and updated every 0.5 ms. Between two updates, the gains and the coefficients of the lines, the diffusion, the depth and the EQs move linearly, sample by sample, as steps would sound like a zipper. Times and frequencies are smoothed as their logarithms, so they move in even ratios.
- Once the smoothers have settled, the updates leave the network alone.

### Numbers

The signal is f32, coefficients are computed in f64. Every delay line and every state of a recursive filter flushes values below 10⁻²⁰ (−400 dB) to 0 (`cody_dsp::flush`): a decaying loop would otherwise reach the subnormal numbers within seconds, which slow most processors down many times, should the host not flush them itself. Input that is NaN or infinite becomes 0 before it reaches the reverb.

The reverb tells the host how long its tail lasts after the input stopped, until it is 90 dB down: the pre-delay and its echoes, then 1.5 times the longest reverberation time, and a tenth of a second for the effects; while frozen, it asks to be kept running.

## The window

The window (`crates/cody-reverb/src/editor.rs`) is drawn with egui through nice-plug's adapter, from the suite's fork, with the workaround that gives it the keyboard focus while it edits text, on a framebuffer without sRGB, as egui converts the colors itself (`cody_gui::app`). Its frame is the one all plugins of the suite share (`crates/cody-gui`): the header with the plugin's name, the tabs, the about button and the bypass, the presets below it, the rows of parameters with their locks, and the about window. It has three tabs and an about window:

- **Main:** the reverb's main controls, the effects' switches and mixes, the effect order with buttons that move each place earlier or later, and the levels.
- **Details:** every parameter of the reverb and the effects, by section.
- **EQ:** the curve of each EQ, from `cody_dsp::eq::response_db` (`cody_gui::widgets::curve`), and its parameters.
- **About:** the version, the license, the larger libraries with their licenses, and the research the signal processing rests on (`cody_reverb_core::about`, shown by `cody_gui::about`).

Every control is a slider or switch of nice-plug: it tells the host where an automation gesture starts and ends, resets on a double click, and takes typed values in the system's language, through the core's parameter model. Its size is fixed. The tabs and the about button have a fixed width, the same in both languages, so `utils/screenshots.sh` finds them.

## Presets

A preset (`cody_reverb_core::preset`, in the format of `cody_model::preset` that the plugins of the suite share) is a name and a value for every parameter but the bypass, which is the host's, saved as a JSON file that users can read, write and share:

```json
{ "format": "cody-reverb-preset", "version": 1, "name": "Hall", "values": { "rev_time": 2.5, "rev_size": 0.7 } }
```

- **Reading never trusts a file:** larger than 64 KB is refused; values are clamped to their ranges; parameters a file doesn't name keep their defaults; IDs this version doesn't know are left out, as a newer version may have added them; names lose control characters and are cut to 64 characters.
- **Versions:** a file names the version of its format. One of a version this one doesn't know, made by a newer Cody Reverb, is refused with a message; one of an older version is brought up to this one first (`Model::migrate`, which `cody_reverb_core::model` implements). Version 1 is the first, so there is nothing to bring up yet.
- **Factory presets** (`cody_reverb_core::factory`): twelve, from a small room to an endless pad, each the defaults with the values that make it, with names in both languages.
- **Randomizer** (`cody_model::random`, with Cody Reverb's ranges in `cody_reverb_core::random`): new values for the parameters that aren't locked, each within a range that still sounds like a reverb, and the effects and EQs each switched on with a chance of a quarter; the levels, the bypass and the freeze are never randomized. The locks are saved with the project, as the IDs of the locked parameters.
- **The window** applies a preset by setting each parameter as one gesture, so the host records it like a turn of a control; it shows the name of the last preset, which is saved with the project.

Every parser of input from outside has a fuzz target in `fuzz/`: `preset_file` for the preset files and `saved_locks` for the locks in the saved state, with smoke tests in `cody_reverb_core::fuzz`; their checks are shared, in `cody_model::fuzz`.

## Parameters

The parameters are in `cody_reverb_core::params`: each parameter's spec (`cody_model::spec`), with its ID, range, default, unit and scale, and its values as text in English and German, e.g. "2.50 s" and "2,50 s". The plugin lists them once, each with its ID, field and kind, in the order hosts show them, and `cody_glue::params!` makes its host parameters from that table and the specs; a test checks that the IDs are the core's, in its order. Logarithmic ranges have their geometric mean in the middle of the control.

The curves, by their IDs; each point holds the time from the point before:

| ID | Name (English, German) | Values, times between points | Fewest points | Default |
|---|---|---|---|---|
| `pitch` | Pitch curve, Tonhöhenkurve | −12 to 72 semitones above the tail; 0.1 to 2000 ms | 1 | start 48, points 30, 18, 9, 3, 0 after 3, 12, 30, 60, 120 ms, bends 50, 40, 30, 20, 20 % |
| `level` | Level curve, Pegelkurve | 0 to 100 %, starting and ending at 0; 0.05 to 5000 ms | 2 | 100 % after 0.5 ms, held for 150 ms, 0 after 400 ms with a bend of 30 % |

The parameters:

| ID | Name (English, German) | Range | Default |
|---|---|---|---|
| `output` | Output, Ausgang | −24 to +12 dB | 0 dB |
| `bypass` | Bypass, Umgehen | on, off; the host's bypass | off |
| `rev_mix` | Mix, Mischung | 0 to 100 % | 35 % |
| `rev_size` | Size, Größe | 0 to 100 %, a size factor of 0.3 to 2.5 | 50 % |
| `rev_time` | Time, Zeit | 0.1 to 30 s, logarithmic | 2.5 s |
| `rev_bass` | Bass, Bass | 0.5 to 2 × the time below the low crossover, logarithmic | 1.2 × |
| `rev_damping` | Damping, Dämpfung | 0 to 100 %: 1 to 0.1 × the time above the high crossover | 40 % |
| `rev_low_xover` | Low crossover, Übergang tief | 50 to 1000 Hz, logarithmic | 250 Hz |
| `rev_high_xover` | High crossover, Übergang hoch | 1 to 16 kHz, logarithmic | 4 kHz |
| `rev_diffusion` | Diffusion, Diffusion | 0 to 100 % | 70 % |
| `rev_mod_depth` | Mod depth, Modulationstiefe | 0 to 2 ms | 0.5 ms |
| `rev_mod_rate` | Mod rate, Modulationsrate | 0.05 to 5 Hz, logarithmic | 0.7 Hz |
| `rev_predelay` | Pre-delay, Vorverzögerung | 0 to 1000 ms | 20 ms |
| `rev_echo_feedback` | Echo feedback, Echo-Rückkopplung | 0 to 95 % | 0 % |
| `rev_echo_mix` | Echo mix, Echo-Anteil | 0 to 100 % | 0 % |
| `rev_duck_amount` | Ducking, Ducking | 0 to 30 dB | 0 dB |
| `rev_duck_threshold` | Ducking threshold, Ducking-Schwelle | −60 to 0 dB | −24 dB |
| `rev_duck_release` | Ducking release, Ducking-Freigabe | 20 to 2000 ms, logarithmic | 250 ms |
| `rev_width` | Width, Breite | 0 to 200 % | 100 % |
| `rev_freeze` | Freeze, Einfrieren | on, off | off |
| `dry_wet` | Dry/wet, Trocken/Nass | 0 to 100 % | 100 % |
| `wet_gain` | Wet level, Nass-Pegel | −24 to +12 dB | 0 dB |
| `fx_order` | Effect order, Effektreihenfolge | 0 to 119, shown as the names in their order | 0: reverb, degrade, flanger, chorus, distortion |
| `deg_on`, `deg_mix` | Degrade, Bitcrusher; and its mix | on, off; 0 to 100 % | off; 100 % |
| `deg_rate`, `deg_bits` | Degrade rate, Bitcrusher Rate; Degrade bits, Bitcrusher Bits | 500 Hz to 48 kHz, logarithmic; 2 to 24 bits | 11025 Hz; 8 bits |
| `fl_on`, `fl_mix` | Flanger, Flanger; and its mix | on, off; 0 to 100 % | off; 50 % |
| `fl_rate`, `fl_depth`, `fl_feedback` | Flanger rate, depth, feedback | 0.02 to 5 Hz, logarithmic; 0 to 100 %; −95 to 95 % | 0.25 Hz; 60 %; 50 % |
| `ch_on`, `ch_mix` | Chorus, Chorus; and its mix | on, off; 0 to 100 % | off; 50 % |
| `ch_rate`, `ch_depth` | Chorus rate, depth | 0.05 to 5 Hz, logarithmic; 0 to 10 ms | 0.6 Hz; 3 ms |
| `dist_on`, `dist_mix` | Distortion, Verzerrung; and its mix | on, off; 0 to 100 % | off; 100 % |
| `dist_drive`, `dist_hardness` | Distortion drive, hardness | 0 to 36 dB; 0 (soft) to 100 % (hard) | 12 dB; 0 % |
| `dist_low_cut`, `dist_high_cut` | Distortion low cut, high cut | 20 Hz (off) to 2 kHz; 1 kHz to 20 kHz (off), logarithmic | off; off |
| `pre_eq_on`, `post_eq_on` | Pre-EQ, Vor-EQ; Post-EQ, Nach-EQ | on, off | off |
| `pre_low_cut`, `post_low_cut` | Pre-EQ, Post-EQ low cut | 20 Hz (off) to 2 kHz, logarithmic | off |
| `pre_bass_freq`, `pre_bass`, `post_…` | Pre-EQ, Post-EQ bass frequency and bass | 50 Hz to 1 kHz, logarithmic; −18 to +18 dB | 200 Hz; 0 dB |
| `pre_treble_freq`, `pre_treble`, `post_…` | Pre-EQ, Post-EQ treble frequency and treble | 1 to 16 kHz, logarithmic; −18 to +18 dB | 5 kHz; 0 dB |
| `pre_high_cut`, `post_high_cut` | Pre-EQ, Post-EQ high cut | 1 kHz to 20 kHz (off), logarithmic | off |

Parameter IDs never change, as hosts save projects by them; the names and values are in the system's language (`cody_glue::system_lang`), and a project saved in one language opens in the other. The plugin's IDs, `CLAP_ID` and `VST3_CLASS_ID` in `crates/cody-reverb`, never change either.

## Measurements

`cody_reverb_core::analysis` measures the sound offline, for the tests and `cargo xtask measure`: the reverb's response to an impulse, octave bands from 125 Hz to 16 kHz (two bandpasses of one octave in series), the energy decay curve by Schroeder's backward integration, and the reverberation time fitted to it from −5 to −25 dB (T20) and extrapolated to 60 dB.

What the tests hold the reverb to:

- With the same decay in every band, each octave from 250 Hz to 8 kHz decays within 5 % of the time set, and each octave from 125 Hz to 8 kHz within 2 % of the same octave at 192 kHz, at 44.1, 48, 96 and 192 kHz.
- The bass and the damping shape the bands: twice the time gives about twice the time an octave below the low crossover; a tenth of it a tenth an octave above the high crossover. The shelves are second-order, so the middle band stays within 15 % even at the strongest damping; a second stage of the attenuation filter, a graphic EQ, could correct the rest.
- The level follows the time, 3 dB for twice the time, and changes by less than 1.5 dB over the sizes.
- The tail ends in zeros, not in subnormal numbers; frozen, it keeps its level and takes no new input.
- What the distortion folds back into the band from 20 Hz to 20 kHz stays at least 80 dB below a tone at 44.1 kHz up to a drive of 24 dB, whatever the hardness, 95 dB for the soft shape at 36 dB, and 70 dB for hard clipping at 36 dB, which makes almost a square wave of it.
- No parameter clicks when it jumps from one end of its range to the other (`tests/clicks.rs`): the peak of the output's second difference after the jump stays below three times that before it, beyond what a rise of the level explains. The degrade and the distortion's drive and hardness are left out, as they sharpen the wave by design.
- The load, by `cargo xtask bench` on one core of a cloud development container: 2.9 % at 48 kHz with the defaults, 6.4 % with every effect and EQ on, mostly the distortion's oversampling; about four times that at 192 kHz.

## Cody Cut

Cody Cut, a breakbeat cutter, is made of the same parts: its logic in `crates/cody-cut-core`, its plugin in `crates/cody-cut`, and the shared crates. It is described here as far as it differs from Cody Reverb.

### The signal

Stereo in, stereo out, with a latency of 0 samples. The engine (`cody_cut_core::engine::Engine`) records the last 10 seconds of the input (`cody_dsp::record`), two bars of 4/4 down to 48 beats per minute, and plays cuts of it while the host's transport runs, in the host's tempo and time signature (`cody_dsp::time::Transport`). While the transport stands, the input passes.

```text
in ─┬─ recording ─ cuts of the plan, in up to 3 voices: snap, reverse, pitch, tape stop, gate, crush, filter ─┬─ mix ─ level ─ bypass ─ out
    ├─ onset detector ─ onsets ─────────────┘ (snap)                                                         │
    └──────────────────────────────────────────── dry ───────────────────────────────────────────────────────┘
```

1. **The plan** (`plan`): each phrase of one, two or four bars gets a plan when it begins, from the settings, the seed and the phrase's number: blocks of whole steps of the grid, each a cut that plays once or repeats, plays as it came in, or rolls, after the procedures of Nick Collins' BBCut library as its documentation describes them, implemented anew. Classic follows `BBCutProc11`, blocks of mostly small odd numbers of steps; Warp `WarpCutProc1`, blocks of two to four steps as statements and rolls, even ones and ones that speed up in a geometric series; Change ringing `CampCutProc`, four blocks of a bar that swap places in pairs from bar to bar, as in the plain hunt. A phrase may end in a roll. The chaos moves a cut's source to another step of the bar; each cut gets its effects by their chances. Making a plan doesn't allocate, so the audio thread makes it, and as a plan follows only from its settings, the seed and the phrase, the same phrase cuts the same on every pass and an export sounds as the playback.
2. **Cuts:** each cut plays in a voice of its own from the recording, at the place its source gives, moved back by whole bars until it lies in what has come in; one that would reach further back than the recording plays the input as it comes. A voice fades in over the fade time while the others fade out, so the edges don't click; up to three play at once.
3. **Effects of a cut:** reverse; pitch, up to the pitch range higher or lower, read faster or slower as a sampler does; tape stop, slowing down to a stop over the cut; gate, which lets through a share of it; crush, a lower sample rate and fewer bits; filter, a low pass from 400 Hz to 4 kHz or a high pass from 300 Hz to 3 kHz.
4. **Snapping to transients:** an onset detector (`cody_dsp::onset`) listens to the input, after SuperFlux (Böck and Widmer, DAFx 2013): the spectral flux of a logarithmic filterbank of 24 bands per octave, with a maximum filter across bands that keeps vibrato from counting, and peak picking online. It finds where each transient's attack begins, within a millisecond, and the engine remembers the last 512. With snapping on, a cut begins on the transient nearest to its source within the snap range, but never on what hasn't come in while it plays. The sensitivity sets the detector's threshold.
5. **MIDI keys:** C1 cuts while held, even with the cutting off; D1 rolls the step where it was struck while held; E1 plays the cuts that start while it is held backwards.
6. **Mix, output level and bypass:** the cuts against the input, then the level from −24 to +12 dB, and the bypass, each faded.

Times are in beats of the song, which the host's tempo turns into seconds; the fades, the snap range and the detector's windows are in milliseconds, its filterbank in Hz, so Cody Cut sounds the same at every sample rate, which the tests check at 44.1, 48, 96 and 192 kHz. It tells the host to keep it running while its input is silent, as it plays what it recorded.

### The window

The window (`crates/cody-cut/src/editor.rs`) has the same frame as Cody Reverb's, two tabs and the about window:

- **Cuts:** the pattern (cutting, style, grid, phrase, density, repeats, chaos, seed), the rolls, and the mix, fade and output.
- **Effects:** the chances of the effects with their settings, the snapping to transients, and the MIDI keys.

Both tabs show the cut plan of the phrase that plays: the window makes the plan itself, with the core's planner, from the parameters and where the transport stands, which the playhead tells it, and draws its cuts as blocks colored by kind (as played, cut, repeat, roll), each with the step of a bar it plays from and the marks of its effects (`cody_cut_core::view`), over the grid of steps and bars, with the playhead.

### Presets and parameters

Presets, their files and the randomizer work as Cody Reverb's, with the format `cody-cut-preset`, seven factory presets (`cody_cut_core::factory`), and the fuzz targets `cut_preset_file` and `cut_saved_locks`. The randomizer leaves the switches of the cutting and the snapping, the mix, the output level and the bypass alone.

The curves, by their IDs; each point holds the time from the point before:

| ID | Name (English, German) | Values, times between points | Fewest points | Default |
|---|---|---|---|---|
| `pitch` | Pitch curve, Tonhöhenkurve | −12 to 72 semitones above the tail; 0.1 to 2000 ms | 1 | start 48, points 30, 18, 9, 3, 0 after 3, 12, 30, 60, 120 ms, bends 50, 40, 30, 20, 20 % |
| `level` | Level curve, Pegelkurve | 0 to 100 %, starting and ending at 0; 0.05 to 5000 ms | 2 | 100 % after 0.5 ms, held for 150 ms, 0 after 400 ms with a bend of 30 % |

The parameters:

| ID | Name (English, German) | Range | Default |
|---|---|---|---|
| `output` | Output, Ausgang | −24 to +12 dB | 0 dB |
| `bypass` | Bypass, Umgehen | on, off; the host's bypass | off |
| `mix` | Mix, Mischung | 0 to 100 % | 100 % |
| `cut_on` | Cutting, Schneiden | on, off | on |
| `style` | Style, Verfahren | Classic, Warp, Change ringing | Classic |
| `grid` | Grid, Raster | 1/8, 1/16, 1/32, 1/8 triplets, 1/16 triplets | 1/16 |
| `phrase` | Phrase, Phrase | 1, 2, 4 bars | 2 bars |
| `density` | Density, Dichte | 0 to 100 % | 60 % |
| `repeats` | Repeats, Wiederholungen | 1 to 4 | 2 |
| `chaos` | Chaos, Chaos | 0 to 100 % | 50 % |
| `roll_chance`, `roll_length` | Roll chance, Roll-Chance; Roll length, Roll-Länge | 0 to 100 %; 12.5 to 100 % of a bar | 30 %; 50 % |
| `roll_speed`, `accel` | Roll speed, Roll-Tempo; Acceleration, Beschleunigung | 1 to 4 per step; 0.5 to 0.95 × | 2; 0.8 × |
| `seed` | Seed, Seed | 0 to 999 | 1 |
| `fade` | Fade, Überblendung | 0.5 to 20 ms, logarithmic | 3 ms |
| `snap`, `snap_range`, `snap_sensitivity` | Snap to transients, Einrastbereich, Empfindlichkeit | on, off; 1 to 50 ms; 0 to 100 % | on; 20 ms; 50 % |
| `fx_reverse`, `fx_pitch`, `fx_tape`, `fx_gate`, `fx_crush`, `fx_filter` | Reverse, Pitch, Tape stop, Gate, Crush, Filter | 0 to 100 % each | 10 %, 10 %, 5 %, 10 %, 5 %, 10 % |
| `fx_pitch_range`, `fx_gate_length` | Pitch range, Tonhöhen-Bereich; Gate length, Gate-Länge | 1 to 24 semitones; 10 to 90 % | 12; 50 % |
| `fx_crush_bits`, `fx_crush_rate` | Crush bits, Bitcrusher Bits; Crush rate, Bitcrusher Rate | 2 to 16 bits; 1 to 22.05 kHz, logarithmic | 6 bits; 8 kHz |

Its IDs, `CLAP_ID` and `VST3_CLASS_ID` in `crates/cody-cut`, never change.

## Cody Kick

Cody Kick, a kick drum synthesizer, is made of the same parts: its logic in `crates/cody-kick-core`, its plugin in `crates/cody-kick`, and the shared crates. It is described here as far as it differs from Cody Reverb.

### The signal

An instrument: MIDI notes in, stereo out, the same on both channels, with a latency of 0 samples. The engine (`cody_kick_core::engine::Engine`) plays one kick at a time; a new note cuts the kick before, which fades out over 3 ms, and note-offs don't end a kick.

```text
note ─┬─ oscillator: pitch curve, level ─────┬─ stages 1 to 4 (left) ──┬─ + ─ level ─ bypass ─ out (both channels)
      ├─ punch: click or noise ─ (distorted) ┘                         │
      │                        └─ (past) ──────────────────────────────┤
      └─ reverse bass: swell into the next beat ─ stages 1 to 4 (right) ┘ ducked by the kick
```

1. **Kick:** an oscillator (`cody_dsp::osc`) with a sine, triangle, saw or square wave, whose steps and corners the polyBLEP and polyBLAMP round off (Välimäki and Huovilainen 2007; Esqueda, Välimäki and Bilbao 2016), so the high start of a kick doesn't fold back. Its pitch follows the pitch curve (`cody_dsp::curve`): from its start through up to 32 points, each reached in its time along its bend, into the tail, whose note is the key struck, moved by the tuning; its level follows the level curve, from silence through its points back to silence, where the kick ends. A softly struck key plays softer by the velocity's share.
2. **Punch:** a click, a short sine at the punch's tone, or noise in a band around it, which falls by 60 dB in the punch's decay, or a sample, which plays to its end at its own rate, read along straight lines between its frames, at the punch's level; added after the distortion, or before it if distorted. The samples (`cody_kick_core::sample`) come from WAV files of 8 to 32 bits or 32-bit floats, 8 to 384 kHz and up to 32 channels, mixed to one, of which the first two seconds are kept, clipped to full scale; a new sample stops the one that plays.
3. **Distortion:** up to four stages in series, each the suite's distortion (`cody_dsp::effects::distortion`) with its drive and hardness, a low cut before and a high cut after it, at four times the sample rate with halfband filters and antiderivative antialiasing, as in Cody Reverb.
4. **Reverse bass:** after each kick, a tone at the tail's pitch, moved by its own pitch, swells along its bend from a share of a beat before the next beat into it, in the host's tempo, or 120 beats per minute while the host gives none, and ends there in 3 ms, as a reversed tail does; the next kick cuts it as well. It goes through the other channel of the same stages, so it is distorted alike without mixing with the kick before, and the kick's level lowers it by the ducking.
5. **Output level and bypass,** each faded.

Times are in seconds or beats of the host's tempo, frequencies in Hz, so Cody Kick sounds the same at every sample rate, which the tests check at 44.1, 48, 96 and 192 kHz. While a kick, its punch or a reverse bass still sounds or is to come, it tells the host to keep it running, as a reverse bass may follow a silence; otherwise the host may let it sleep until the next note.

### The window

The window (`crates/cody-kick/src/editor.rs`) has the same frame as Cody Reverb's, three tabs and the about window:

- **Kick:** the curve editor, and the tone (tuning, wave, velocity, output), the punch with the button that loads its sample and the sample's name, and the reverse bass.
- **Curve:** the curve editor, and the start and points of both curves in two tables, a row for each with its time, value and bend.
- **Distortion:** the four stages.

The curve editor (`cody_gui::curve_editor`) shows the pitch or the level curve, as a switch above it picks, over the other: a circle at the start and at each point moves it, its time to the side and its value up and down, a diamond halfway along each way bends it, and a double click on a diamond straightens it. A double click on the area adds a point there, one on a point removes it, as long as the curve keeps its fewest points, and the right-click menu resets the curve. Where the spec fixes the start or the end, as the level's silence, they stay. The time runs on a square-root axis, so the first milliseconds get room, over the shortest span that holds both curves, which stays while a point is dragged. The curves are no host parameters, so hosts don't automate them: each change goes to the store, and once a drag or an edit is done the editor tells the host that the project changed, through the fork's `mark_state_dirty` (CLAP's `mark_dirty`, VST3's `setDirty`), so it asks to save. The editor knows a curve only by its index in the model, so other plugins of the suite can use it.

### Presets and parameters

Presets, their files and the randomizer work as Cody Reverb's, with the format `cody-kick-preset`, seven factory presets (`cody_kick_core::factory`), and the fuzz targets `kick_preset_file`, `kick_saved_locks` and `kick_saved_curves`; `kick_sample_file` fuzzes the WAV files of the samples. Presets hold the curves under `curves`, by their IDs `pitch` and `level`, each with its start and its points, the time from the point before in seconds, the value and the bend; the project saves them under the key `curves` besides the parameters, and the path of the sample under `punch-sample`, which presets don't hold. The randomizer draws both curves too, unless they are locked, within ranges that still make a kick; it leaves the output level, the bypass, the tuning, the velocity, the pitch of the last point, which is the tail's, and that of the reverse bass alone, and picks a click or noise as punch.

The curves, by their IDs; each point holds the time from the point before:

| ID | Name (English, German) | Values, times between points | Fewest points | Default |
|---|---|---|---|---|
| `pitch` | Pitch curve, Tonhöhenkurve | −12 to 72 semitones above the tail; 0.1 to 2000 ms | 1 | start 48, points 30, 18, 9, 3, 0 after 3, 12, 30, 60, 120 ms, bends 50, 40, 30, 20, 20 % |
| `level` | Level curve, Pegelkurve | 0 to 100 %, starting and ending at 0; 0.05 to 5000 ms | 2 | 100 % after 0.5 ms, held for 150 ms, 0 after 400 ms with a bend of 30 % |

The parameters:

| ID | Name (English, German) | Range | Default |
|---|---|---|---|
| `output` | Output, Ausgang | −24 to +12 dB | 0 dB |
| `bypass` | Bypass, Umgehen | on, off; the host's bypass | off |
| `tune` | Tune, Stimmung | −24 to +24 semitones | 0 |
| `velocity` | Velocity, Anschlag | 0 to 100 % | 50 % |
| `wave` | Wave, Wellenform | Sine, Triangle, Saw, Square | Sine |
| `punch` | Punch, Punch | Click, Noise, Sample | Click |
| `punch_level`, `punch_decay`, `punch_tone` | Punch level, Punch-Pegel; Punch decay, Punch-Abklingen; Punch tone, Punch-Klang | 0 to 100 %; 1 to 100 ms, logarithmic; 200 Hz to 16 kHz, logarithmic | 40 %; 12 ms; 3 kHz |
| `punch_distort` | Punch distorted, Punch verzerrt | on, off | off |
| `dist_1_on` to `dist_4_on` | Stage 1, Stufe 1, … | on, off | on, off, off, off |
| `dist_1_drive` to `dist_4_drive` | Stage 1 drive, Stufe 1 Stärke, … | 0 to 36 dB | 18, 12, 12, 12 dB |
| `dist_1_hardness` to `dist_4_hardness` | Stage 1 hardness, Stufe 1 Härte, … | 0 to 100 % | 30, 50, 50, 50 % |
| `dist_1_low_cut` to `dist_4_low_cut` | Stage 1 low cut, Stufe 1 Hochpass, … | 20 Hz (off) to 2 kHz, logarithmic | 20 Hz |
| `dist_1_high_cut` to `dist_4_high_cut` | Stage 1 high cut, Stufe 1 Tiefpass, … | 1 kHz to 20 kHz (off), logarithmic | 20 kHz |
| `rb_on` | Reverse bass, Reverse Bass | on, off | off |
| `rb_level`, `rb_length` | Reverse bass level, Reverse-Bass-Pegel; Reverse bass length, Reverse-Bass-Länge | 0 to 100 %; 12.5 to 75 % of a beat | 70 %; 50 % |
| `rb_pitch`, `rb_bend` | Reverse bass pitch, Reverse-Bass-Tonhöhe; Reverse bass bend, Reverse-Bass-Biegung | −24 to +24 semitones from the tail; −100 to 100 % | 0; −50 % |
| `rb_duck` | Reverse bass ducking, Reverse-Bass-Ducking | 0 to 100 % | 100 % |

Its IDs, `CLAP_ID` and `VST3_CLASS_ID` in `crates/cody-kick`, never change.
