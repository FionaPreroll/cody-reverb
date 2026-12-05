# Cody Sound Suite

The Cody Sound Suite is a set of three audio plugins, as VST3 and CLAP for Windows, macOS and Linux, written in Rust on [nice-plug](https://codeberg.org/RustAudio/nice-plug):

| Plugin | What it is |
|---|---|
| [Cody Reverb](#cody-reverb) | An algorithmic stereo reverb: a feedback delay network with pre-delay and ducking, four effects in an order of your choice and an EQ before and after |
| [Cody Cut](#cody-cut) | A breakbeat cutter: cuts, repeats and rolls the last bars in the DAW's tempo, after Nick Collins' BBCut |
| [Cody Kick](#cody-kick) | A kick drum synthesizer for hardstyle, rawstyle, techno and drum and bass, played by MIDI notes |

All three are meant to sound the same at every sample rate from 44.1 to 192 kHz, and none has latency. Each has a window of its own, factory presets, preset files and a randomizer. The windows, parameter names and values follow the language of your operating system: German on German systems, English on all others.

> **Early development.** There is no release yet: the downloads below are the latest builds of `main`.

## Installing

The plugins run in any DAW that loads VST3 or CLAP plugins.

Download the archives for your system from the pre-release [`snapshot`](https://github.com/FionaPreroll/cody-sound-suite/releases/tag/snapshot), which always has the latest build of `main`, or from a [release](https://github.com/FionaPreroll/cody-sound-suite/releases) once there is one. Take `cody-sound-suite-<system>.zip` for all three plugins at once, or the archive of a single plugin, `<plugin>` being `cody-reverb`, `cody-cut` or `cody-kick`: `cody-cut-windows-x86_64.zip`, for example, holds only `CodyCut.vst3` and `CodyCut.clap`.

| System | Archive | Copy the `.vst3` bundles to | Copy the `.clap` bundles to |
|---|---|---|---|
| Windows 10 or newer (x86_64) | `cody-sound-suite-windows-x86_64.zip` or `<plugin>-windows-x86_64.zip` | `C:\Program Files\Common Files\VST3` | `C:\Program Files\Common Files\CLAP` |
| macOS (Intel and Apple silicon) | `cody-sound-suite-macos-universal.zip` or `<plugin>-macos-universal.zip` | `~/Library/Audio/Plug-Ins/VST3` | `~/Library/Audio/Plug-Ins/CLAP` |
| Linux (x86_64) | `cody-sound-suite-linux-x86_64.zip` or `<plugin>-linux-x86_64.zip` | `~/.vst3` | `~/.clap` |

Then let your DAW rescan its plugins.

On macOS, the bundles are signed ad hoc but not notarized, so macOS may refuse to load them. Allow each plugin you copied once with its line:

```sh
xattr -dr com.apple.quarantine ~/Library/Audio/Plug-Ins/VST3/CodyReverb.vst3 ~/Library/Audio/Plug-Ins/CLAP/CodyReverb.clap
xattr -dr com.apple.quarantine ~/Library/Audio/Plug-Ins/VST3/CodyCut.vst3 ~/Library/Audio/Plug-Ins/CLAP/CodyCut.clap
xattr -dr com.apple.quarantine ~/Library/Audio/Plug-Ins/VST3/CodyKick.vst3 ~/Library/Audio/Plug-Ins/CLAP/CodyKick.clap
```

Then let your DAW rescan its plugins again.

## Presets and the randomizer

Every plugin has the same bar under its tabs. Pick one of the factory presets from the list, or **Load…** a preset file and **Save…** the current settings as one. Preset files are JSON, so they can be read and shared; a file from a newer version of the plugin, or one of another plugin, is refused with a message rather than read wrongly.

**Randomize** sets the parameters to random values within ranges that still sound good, and leaves alone every parameter whose box in front of its name is ticked: tick the box of a parameter to keep it. The ticked boxes are saved with the project. Each plugin's section says what else the randomizer leaves alone.

## Cody Reverb

Cody Reverb is an algorithmic stereo reverb: a feedback delay network with pre-delay and ducking, four effects in an order of your choice (degrade, flanger, chorus, distortion), and an EQ before and after. It needs only a few percent of one CPU core.

### The window

The window has three tabs: **Main** with the reverb's main controls, the effects' switches and mixes, their order and the levels; **Details** with every parameter of the reverb and the effects; and **EQ** with the curves of both EQs. Drag a slider, double-click it to reset it, or click its value and type one, e.g. `2.5 s` or `250 ms`. **About** names the version, the license, the libraries and the research.

### Presets

Cody Reverb has twelve factory presets, from a small room to an endless pad. Its randomizer switches each effect and EQ on with a chance of a quarter, and leaves the levels, the bypass and the freeze alone.

### Parameters

| Parameter | Range | What it does |
|---|---|---|
| Mix | 0 to 100 % | The share of the reverb, at equal power with the dry signal |
| Size | 0 to 100 % | The size of the room. Changing it while the reverb rings bends its pitch, like tape |
| Time | 0.1 to 30 s | How long the reverb takes to fall by 60 dB, in the middle band |
| Bass | 0.5 to 2 × | The time below the low crossover, as a factor of the time |
| Damping | 0 to 100 % | How much faster the highs die away above the high crossover, up to ten times |
| Low crossover, High crossover | 50 to 1000 Hz, 1 to 16 kHz | Where the bass and the damping take over |
| Diffusion | 0 to 100 % | How fast the echoes grow dense |
| Mod depth, Mod rate | 0 to 2 ms, 0.05 to 5 Hz | How far and how fast the delay lines drift, which smooths out metallic resonances |
| Pre-delay | 0 to 1000 ms | The delay before the reverb |
| Echo feedback, Echo mix | 0 to 95 %, 0 to 100 % | Repeats of the pre-delay, each a little darker, and how much of them you hear beside the reverb |
| Ducking, Ducking threshold, Ducking release | 0 to 30 dB, −60 to 0 dB, 20 to 2000 ms | Lowers the reverb, by up to the ducking, while the input is above the threshold, and lets it back in the release |
| Width | 0 to 200 % | The stereo width of the reverb, from mono to extra wide |
| Freeze | on, off | Holds the reverb forever and takes no new input |
| Degrade: on, mix, rate, bits | 500 Hz to 48 kHz, 2 to 24 bits | Holds the signal at a lower sample rate and rounds it to fewer bits, for the sound of old samplers |
| Flanger: on, mix, rate, depth, feedback | 0.02 to 5 Hz, 0 to 100 %, −95 to 95 % | A short delay that sweeps, for moving notches |
| Chorus: on, mix, rate, depth | 0.05 to 5 Hz, 0 to 10 ms | Three drifting voices per side, for width and shimmer |
| Distortion: on, mix, drive, hardness, low cut, high cut | 0 to 36 dB, soft to hard | Saturates from soft to hard clipping, oversampled four times, with filters before and after |
| Effect order | 120 orders | The order of the reverb and the four effects |
| Pre-EQ, Post-EQ: on, low cut, bass frequency, bass, treble frequency, treble, high cut | 20 Hz to 2 kHz, ±18 dB, 1 to 20 kHz | An EQ before and after the effects; the cuts are off at the ends of their ranges |
| Dry/wet | 0 to 100 % | The share of the processed signal against the input |
| Wet level | −24 to +12 dB | The level of the processed signal |
| Output | −24 to +12 dB | The output level |
| Bypass | on, off | Passes the signal through unchanged |

Every change is smoothed or faded, so turning or automating a parameter doesn't click; a new effect order briefly fades to the signal without the reverb and the effects, for 20 ms. The plugin sounds the same at every sample rate from 44.1 to 192 kHz, except the degrade, which folds back a little differently, and has no latency.

## Cody Cut

Cody Cut is a breakbeat cutter: while your DAW plays, it records its input and plays the last bars again in new cuts, repeats and rolls, in the DAW's tempo and time signature, without latency. Each phrase of one, two or four bars gets a plan of its own from the settings and the seed, so the same settings and seed cut the same phrase the same way. It follows the ideas of Nick Collins' BBCut library in three styles:

- **Classic**: blocks of odd sizes, three, five or seven steps, repeated, which cut across the beat.
- **Warp**: statements and rolls, even ones and ones that speed up.
- **Change ringing**: the blocks of a bar swapped in the pattern of four bells.

A phrase can end in a roll, and single cuts can play backwards, higher or lower, stop like tape, be gated, crushed or filtered, each by its chance. Cuts begin on the transients of what they play, the hit of a drum a few milliseconds off the grid, which an onset detector after SuperFlux finds in the input. Three MIDI keys play it live: C1 cuts while held, even with the cutting off, D1 rolls the step where it was struck, and E1 plays the cuts that start backwards.

### The window

The window has two tabs, **Cuts** and **Effects**, and both show the cut plan of the phrase that plays: each cut as a block with the step of a bar it plays from and the marks of its effects, and the playhead. It has seven factory presets; preset files and the randomizer work as described in [Presets and the randomizer](#presets-and-the-randomizer), and the randomizer also leaves the output level, the mix, the bypass and the switch of the cutting alone.

### Parameters

| Parameter | Range | What it does |
|---|---|---|
| Cutting | on, off | Cuts while the DAW plays; off, the input passes, but C1 still cuts |
| Style | Classic, Warp, Change ringing | How the phrase is cut |
| Grid | 1/8, 1/16, 1/32, 1/8 and 1/16 triplets | The smallest step of the cuts |
| Phrase | 1, 2 or 4 bars | How long a plan lasts |
| Density | 0 to 100 % | The chance that a block is cut rather than played as it came in |
| Repeats | 1 to 4 | The most times a cut plays in a row |
| Chaos | 0 to 100 % | The chance that a cut plays from another place of the bar than its own |
| Seed | 0 to 999 | The number the plans follow |
| Roll chance, Roll length, Roll speed, Acceleration | 0 to 100 %, 12.5 to 100 % of a bar, 1 to 4 per step, 0.5 to 0.95 × | The roll at the end of a phrase: how often, how long, how fast, and how much faster each cut of a warp roll gets |
| Fade | 0.5 to 20 ms | The crossfade at the edges of the cuts |
| Snap to transients, Snap range, Sensitivity | on, off, 1 to 50 ms, 0 to 100 % | Moves the beginning of a cut to the nearest transient within the range; a higher sensitivity finds softer ones |
| Reverse, Pitch, Tape stop, Gate, Crush, Filter | 0 to 100 % | The chance of each effect on a cut |
| Pitch range, Gate length, Crush bits, Crush rate | 1 to 24 semitones, 10 to 90 %, 2 to 16 bits, 1 to 22.05 kHz | How far a cut plays higher or lower at most, how much of it a gate lets through, and the crusher |
| Mix, Output, Bypass | 0 to 100 %, −24 to +12 dB, on, off | The share of the cuts against the input, the output level, and the bypass |

## Cody Kick

Cody Kick is a kick drum synthesizer for hardstyle, rawstyle, techno and drum and bass, an instrument played by MIDI notes. Each note strikes a kick: an oscillator whose pitch falls along a curve into the tail, whose note is the key struck, so the kick follows the key of the song, and whose level follows a second curve; a punch on top, a click or noise; up to four stages of distortion in series; and, if you like, a reverse bass that swells after each kick into the next beat, in the DAW's tempo, and that the kick ducks. A new kick cuts the one before, without a click. It has no latency and sounds the same at every sample rate from 44.1 to 192 kHz.

### The window

The window has three tabs. **Kick** and **Curve** show the pitch or the level curve over the other; **Pitch** and **Level** above it switch between them, and the box beside them keeps the curve from the randomizer. Drag a circle to move a point, its time to the side and its value up and down, drag a diamond to bend the way to it, and double-click a diamond to straighten it. Double-click the curve to add a point there, up to 32, and double-click a point to remove it; right-click to reset the curve. The level starts and ends in silence, and the kick ends where its level does. The time runs on a square-root scale, so the first milliseconds, where the pitch falls fastest, get room. The curves aren't parameters the DAW automates; the project and the presets save them. **Kick** holds the tone, the punch and the reverse bass; **Load sample…** under the punch picks a WAV file for the punch, 8 to 32 bits or 32-bit floats at 8 to 384 kHz, of which the first two seconds play, mixed to one channel. The project remembers where the file is and loads it again; if it is gone, the punch stays silent until you load it anew. **Curve** holds the points of both curves in tables, to drag or type, and **Distortion** the four stages. It has seven factory presets, from Euphoric and Rawstyle to Boom; preset files and the randomizer work as described in [Presets and the randomizer](#presets-and-the-randomizer), and the randomizer also draws both curves, leaves the tuning, the velocity, the pitch of the tail and of the reverse bass, the output level and the bypass alone.

### Curves and parameters

| Curve | Range | What it does |
|---|---|---|
| Pitch | −12 to 72 semitones, 0.1 to 2000 ms between points | The pitch, in semitones above the tail; the last point is where it ends. A positive bend falls fast first, as a drum's pitch does |
| Level | 0 to 100 %, 0.05 to 5000 ms between points | The level, from silence back to silence, where the kick ends |

| Parameter | Range | What it does |
|---|---|---|
| Tune | −24 to +24 semitones | Moves the tail from the key struck |
| Wave | Sine, Triangle, Saw, Square | The oscillator's wave, without aliasing |
| Velocity | 0 to 100 % | How much softer a softly struck key plays |
| Punch, Punch level, Punch decay, Punch tone | Click, Noise, Sample; 0 to 100 %, 1 to 100 ms, 200 Hz to 16 kHz | The punch on top: a short tone or a band of noise at the tone's frequency, which falls in the decay, or the sample you load, at its own pitch and length |
| Punch distorted | on, off | Sends the punch through the distortion, or past it |
| Stage 1 to 4, drive, hardness, low cut, high cut | on, off; 0 to 36 dB, 0 to 100 %, 20 Hz to 2 kHz, 1 to 20 kHz | Each stage of the distortion, from soft to hard, with a low cut before and a high cut after it, oversampled four times |
| Reverse bass, level, length, pitch, bend, ducking | on, off; 0 to 100 %, 12.5 to 75 % of a beat, −24 to +24 semitones, −100 to 100 %, 0 to 100 % | The tone that swells into the next beat: how loud, how long before the beat, how far from the tail, how it swells, and how much the kick lowers it |
| Output, Bypass | −24 to +12 dB, on, off | The output level and the bypass |

## Source code and documentation

The suite is one Cargo workspace. Each plugin has a core with its logic, signal processing and texts in plain Rust (`crates/cody-reverb-core`, `crates/cody-cut-core`, `crates/cody-kick-core`), and a thin plugin crate that connects it to the hosts through nice-plug (`crates/cody-reverb`, `crates/cody-cut`, `crates/cody-kick`). What the plugins share is in `crates/cody-dsp` (the signal processing), `crates/cody-model` (languages, parameter specs, presets and the randomizer), `crates/cody-glue` (the host parameters) and `crates/cody-gui` (the parts of the window). `make bundle` builds all six bundles into `target/bundled`.

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): how the plugins work inside
- [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md): building, testing, CI and releasing, and how to contribute
- [CHANGELOG.md](CHANGELOG.md): what changed in each version
- [Issues](https://github.com/FionaPreroll/cody-sound-suite/issues): bugs and ideas

## License

Cody Reverb, Cody Cut and Cody Kick are licensed under the [GNU General Public License v3.0 only](LICENSE). They are built on [nice-plug](https://codeberg.org/RustAudio/nice-plug), the community's successor of nih-plug, under the ISC license, from the suite's [fork](https://github.com/FionaPreroll/nih-plug). Their VST3 support uses the bindings of the [vst3](https://github.com/coupler-rs/vst3-rs) crate, under the MIT or Apache-2.0 license, like Steinberg's VST3 SDK, which has been under the MIT license since version 3.8. Their windows have egui's fonts built in, Ubuntu Light under the Ubuntu Font Licence 1.0, Hack under the MIT License and the Bitstream Vera License, and a few icons of emoji-icon-font under the MIT License, which allow bundling them with any software.
