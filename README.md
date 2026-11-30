# Cody Reverb

Cody Reverb is an algorithmic stereo reverb as a VST3 and CLAP plugin for Windows, macOS and Linux, written in Rust: a feedback delay network with pre-delay and ducking, four effects in an order of your choice (degrade, flanger, chorus, distortion), and an EQ before and after. It is meant to sound the same at every sample rate and to need only a few percent of one CPU core.

> **Early development.** So far Cody Reverb is the frame of the plugin: an output level and a bypass, built and checked for all three systems. The reverb, the effects and the window follow.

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
| Output | −24 to +12 dB | The output level |
| Bypass | on, off | Passes the signal through unchanged |

Changes of both fade over 20 ms, so they don't click. The parameter names follow the language of your operating system: German on German systems, English on all others.

## Documentation

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): how the plugin works inside
- [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md): building, testing, CI and releasing, and how to contribute
- [CHANGELOG.md](CHANGELOG.md): what changed in each version

## License

Cody Reverb is licensed under the [GNU General Public License v3.0 only](LICENSE). Its VST3 support uses nih-plug's VST3 bindings, which are licensed under the GPLv3 as well.
