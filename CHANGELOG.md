# Changelog

All changes users of Cody Reverb can notice are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Cody Reverb as a VST3 and a CLAP plugin for Windows, macOS (Intel and Apple silicon) and Linux, see [Installing](README.md#installing), with an output level and a bypass, both faded over 20 ms.
- Parameter names in English and German, in the language of the operating system.
- The reverb: a feedback delay network of 16 lines with size, time, bass and damping in three bands with two crossovers, diffusion, and modulation, which sounds the same at every sample rate from 44.1 to 192 kHz.
- A pre-delay of up to 1 s with echo feedback and an echo mix, ducking with threshold and release, width, freeze and an equal-power mix.
- Parameter values shown and typed in the language of the operating system, e.g. "2,50 s" in German.
- Four effects, each with its own switch and mix: degrade (sample rate and bits), flanger, chorus, and distortion from soft to hard, oversampled four times, with a low cut before and a high cut after it.
- An effect order of your choice for the reverb and the four effects; a new order briefly fades to the signal without them, so it doesn't click.
- An EQ before and one after the effects, each with a low cut, bass and treble shelves and a high cut, which sound the same at every sample rate.
- Dry/wet and a wet level.
- Presets: twelve factory presets, and loading and saving preset files, which are JSON and refuse what isn't a preset or comes from a newer version.
- A randomizer, which leaves alone the parameters you lock with the box in front of their names.
- A window with three tabs, Main, Details and EQ with the EQs' curves, and an about window; in English and German, as the operating system.
