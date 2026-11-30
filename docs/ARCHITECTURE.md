# Architecture

How Cody Reverb is built inside: its crates, its threads and the path of the signal. So far the plugin is the reverb with its pre-delay, echoes and ducking, an output level and a bypass. The effects, the EQs and the window come next, in the crates described here.

## Crates

| Crate | Holds | Depends on |
|---|---|---|
| `crates/cody-reverb-core` | The logic as plain Rust: the building blocks of the signal processing (`dsp`), the reverb (`reverb`), the processing of the plugin (`engine`), the output level and its fades (`gain`), the parameter model (`params`), the texts (`i18n`) and the measurements of the sound (`analysis`). Later also the effects, the EQs, the chain with its order and the presets. | No crate with plugin APIs, GUI or I/O; `make lint` checks it |
| `crates/cody-reverb` | The plugin: nih-plug, the host parameters built from the parameter model, and the language of the system. Later also the window, the background thread for preset files, and the saved state. | `cody-reverb-core`, nih-plug, sys-locale |
| `xtask` | The bundler, `cargo xtask bundle cody-reverb --release`, and the offline rendering and measuring of the sound, `cargo xtask render` and `cargo xtask measure`, see [DEVELOPMENT.md](DEVELOPMENT.md#rendering-and-measuring). | nih-plug's xtask, `cody-reverb-core`, hound, anyhow |

The core can be tested without a host, to 100 % of its lines and functions. The plugin crate only translates between nih-plug and the core.

## Threads

So far only the host's threads run the plugin's code. The audio thread runs `process`, which never allocates, locks or reads files: the engine's delay lines are allocated when the host activates the plugin, for its sample rate, in `initialize`. Work that does allocate, e.g. reading preset files, will run on a background thread of the plugin's own, as in AudioRef, and hand its results to the audio thread through lock-free queues.

## The signal

Stereo in, stereo out, with a latency of 0 samples. The engine (`cody_reverb_core::engine::Engine`) runs each sample through the reverb, then the output level, with the bypass around both:

```text
in ─┬─ pre-delay ─┬─ diffuser ─ (freeze) ─ network ─┬─ + ─ width ─ ducking ─ wet ─┬─ level ─ bypass ─ out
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
7. **Output level and bypass** (`gain`): the level from −24 to +12 dB, and the bypass to the unprocessed input, each faded over 20 ms.

Every length, time and rate is set in seconds or Hz and converted with the sample rate, so the reverb sounds the same at every rate from 44.1 to 192 kHz; `tests/decay.rs` checks the reverberation time of each octave band at 44.1, 48, 96 and 192 kHz.

### Smoothing

No parameter clicks when it jumps from one end of its range to the other (`tests/clicks.rs`):

- The mix, the width, the echo mix, the size and the input of the network are smoothed sample by sample, the size by two smoothers in series, so its change, which bends the pitch while the lines grow or shrink, starts without a kink.
- The decay, the diffusion, the modulation depth, the echo feedback and the ducking are smoothed and updated every 0.5 ms. Between two updates, the gains and the coefficients of the lines, the diffusion and the depth move linearly, sample by sample, as steps in a feedback loop would sound like a zipper. Times and frequencies are smoothed as their logarithms, so they move in even ratios.
- Once the smoothers have settled, the updates leave the network alone.

### Numbers

The signal is f32, coefficients are computed in f64. Every delay line and every state of a recursive filter flushes values below 10⁻²⁰ (−400 dB) to 0 (`dsp::flush`): a decaying loop would otherwise reach the subnormal numbers within seconds, which slow most processors down many times, should the host not flush them itself. Input that is NaN or infinite becomes 0 before it reaches the reverb.

The reverb tells the host how long its tail lasts after the input stopped, until it is 90 dB down: the pre-delay and its echoes, then 1.5 times the longest reverberation time; while frozen, it asks to be kept running.

## Parameters

The parameter model is in `cody_reverb_core::params`: each parameter's ID, range, default, unit and scale, and its values as text in English and German, e.g. "2.50 s" and "2,50 s". The plugin builds its host parameters from it; logarithmic ranges have their geometric mean in the middle of the control.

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

Parameter IDs never change, as hosts save projects by them; the names and values are in the system's language (`cody_reverb::system_lang`), and a project saved in one language opens in the other. The plugin's IDs, `CLAP_ID` and `VST3_CLASS_ID` in `crates/cody-reverb`, never change either.

## Measurements

`cody_reverb_core::analysis` measures the sound offline, for the tests and `cargo xtask measure`: the reverb's response to an impulse, octave bands from 125 Hz to 16 kHz (two bandpasses of one octave in series), the energy decay curve by Schroeder's backward integration, and the reverberation time fitted to it from −5 to −25 dB (T20) and extrapolated to 60 dB.

What the tests hold the reverb to:

- With the same decay in every band, each octave from 250 Hz to 8 kHz decays within 5 % of the time set, and each octave from 125 Hz to 8 kHz within 2 % of the same octave at 192 kHz, at 44.1, 48, 96 and 192 kHz.
- The bass and the damping shape the bands: twice the time gives about twice the time an octave below the low crossover; a tenth of it a tenth an octave above the high crossover. The shelves are second-order, so the middle band stays within 15 % even at the strongest damping; a second stage of the attenuation filter, a graphic EQ, could correct the rest.
- The level follows the time, 3 dB for twice the time, and changes by less than 1.5 dB over the sizes.
- The tail ends in zeros, not in subnormal numbers; frozen, it keeps its level and takes no new input.
