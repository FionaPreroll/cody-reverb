# Cody Reverb

Cody Reverb is an algorithmic stereo reverb as a VST3 and CLAP plugin for Windows, macOS and Linux, written in Rust: a feedback delay network with pre-delay and ducking, four effects in an order of your choice (degrade, flanger, chorus, distortion), and an EQ before and after. It is meant to sound the same at every sample rate and to need only a few percent of one CPU core.

> **Early development.** So far Cody Reverb is the reverb, with its pre-delay, echoes and ducking, controlled through the host's parameters. The effects, the EQs, the window and presets follow.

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
| Output | −24 to +12 dB | The output level |
| Bypass | on, off | Passes the signal through unchanged |

Every change is smoothed or faded, so turning or automating a parameter doesn't click. The reverb sounds the same at every sample rate from 44.1 to 192 kHz and has no latency. The parameter names and values follow the language of your operating system: German on German systems, English on all others.

## Documentation

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): how the plugin works inside
- [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md): building, testing, CI and releasing, and how to contribute
- [CHANGELOG.md](CHANGELOG.md): what changed in each version

## License

Cody Reverb is licensed under the [GNU General Public License v3.0 only](LICENSE). Its VST3 support uses nih-plug's VST3 bindings, which are licensed under the GPLv3 as well.
