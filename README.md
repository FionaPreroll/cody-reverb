# Cody Reverb

Cody Reverb is an algorithmic stereo reverb as a VST3 and CLAP plugin for Windows, macOS and Linux, written in Rust: a feedback delay network with pre-delay and ducking, four effects in an order of your choice (degrade, flanger, chorus, distortion), and an EQ before and after. It is meant to sound the same at every sample rate and to need only a few percent of one CPU core.

> **Early development.** So far Cody Reverb is the reverb, with its pre-delay, echoes and ducking, the four effects in an order of your choice and the two EQs, in a window of its own, with presets and a randomizer.

## The window

The window has three tabs: **Main** with the reverb's main controls, the effects' switches and mixes, their order and the levels; **Details** with every parameter of the reverb and the effects; and **EQ** with the curves of both EQs. Drag a slider, double-click it to reset it, or click its value and type one, e.g. `2.5 s` or `250 ms`. **About** names the version, the license, the libraries and the research.

## Installing

Cody Reverb runs in any DAW that loads VST3 or CLAP plugins.

Download the archive for your system from the pre-release [`snapshot`](https://github.com/FionaPreroll/cody-reverb/releases/tag/snapshot), which always has the latest build of `main`, or from a [release](https://github.com/FionaPreroll/cody-reverb/releases) once there is one:

| System | Archive | Copy `CodyReverb.vst3` to | Copy `CodyReverb.clap` to |
|---|---|---|---|
| Windows 10 or newer (x86_64) | `cody-reverb-windows-x86_64.zip` | `C:\Program Files\Common Files\VST3` | `C:\Program Files\Common Files\CLAP` |
| macOS (Intel and Apple silicon) | `cody-reverb-macos-universal.zip` | `~/Library/Audio/Plug-Ins/VST3` | `~/Library/Audio/Plug-Ins/CLAP` |
| Linux (x86_64) | `cody-reverb-linux-x86_64.zip` | `~/.vst3` | `~/.clap` |

Then let your DAW rescan its plugins.

On macOS, the bundles are signed ad hoc but not notarized, so macOS may refuse to load them. Allow them once with:

```sh
xattr -dr com.apple.quarantine ~/Library/Audio/Plug-Ins/VST3/CodyReverb.vst3 ~/Library/Audio/Plug-Ins/CLAP/CodyReverb.clap
```

Then let your DAW rescan its plugins again.

## Presets

The bar under the tabs holds the presets. Pick one of the twelve factory presets from the list, from a small room to an endless pad, or **Load…** a preset file and **Save…** the current settings as one. Preset files are JSON, so they can be read and shared; a file from a newer version of Cody Reverb is refused with a message rather than read wrongly.

**Randomize** sets the parameters to random values within ranges that still sound like a reverb, and switches each effect and EQ on with a chance of a quarter. It leaves the levels, the bypass and the freeze alone, and every parameter whose box in front of its name is ticked: tick the box of a parameter to keep it. The ticked boxes are saved with the project.

## Parameters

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

Every change is smoothed or faded, so turning or automating a parameter doesn't click; a new effect order briefly fades to the signal without the reverb and the effects, for 20 ms. The plugin sounds the same at every sample rate from 44.1 to 192 kHz, except the degrade, which folds back a little differently, and has no latency. The parameter names and values follow the language of your operating system: German on German systems, English on all others.

## Documentation

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): how the plugin works inside
- [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md): building, testing, CI and releasing, and how to contribute
- [CHANGELOG.md](CHANGELOG.md): what changed in each version

## License

Cody Reverb is licensed under the [GNU General Public License v3.0 only](LICENSE). Its VST3 support uses nih-plug's VST3 bindings, which are licensed under the GPLv3 as well. Its window has egui's fonts built in, Ubuntu Light under the Ubuntu Font Licence 1.0 and Noto Emoji under the SIL Open Font License 1.1, which allow bundling them with any software.
