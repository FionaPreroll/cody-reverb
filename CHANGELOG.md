# Changelog

All changes users of the Cody Sound Suite, Cody Reverb, Cody Cut and Cody Kick, can notice are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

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
- Cody Cut, a breakbeat cutter, as a second VST3 and CLAP plugin in the same archives: while the DAW plays, it cuts, repeats and rolls the last bars in the DAW's tempo and time signature, in three styles after Nick Collins' BBCut (classic, warp, change ringing), with a plan per phrase of one, two or four bars that the same seed always makes the same.
- Cody Cut's effects on single cuts, each by its chance: reverse, pitch, tape stop, gate, bitcrusher and filter, and a roll at the end of a phrase.
- Cody Cut begins its cuts on the transients of the input within a snap range, found by an onset detector after SuperFlux.
- Cody Cut plays live from MIDI: C1 cuts while held, D1 rolls the step where it was struck, E1 plays the cuts that start backwards.
- Cody Cut's window shows the cut plan of the phrase that plays, with the playhead, in two tabs, Cuts and Effects; with seven factory presets, preset files and the randomizer.
- Cody Kick, a kick drum synthesizer, as a third VST3 and CLAP plugin in the same archives: MIDI notes strike a kick whose pitch falls along a curve into a tail in the key struck, whose level follows a second curve, with a sine, triangle, saw or square wave without aliasing, and a click or noise as punch.
- Cody Kick's distortion: up to four stages in series, each with drive, hardness, a low cut before and a high cut after it, oversampled four times.
- Cody Kick's reverse bass, which swells after each kick into the next beat in the DAW's tempo and which the kick ducks.
- Cody Kick's punch can be a sample: load a WAV file of 8 to 32 bits or 32-bit floats, which plays at its own pitch and length; the project remembers where the file is and loads it again.
- Cody Kick's window draws the pitch or the level curve over the other, as a switch picks: drag the points and bend the ways between them with the mouse, double-click the curve to add a point (up to 32) and a point to remove it, and right-click to reset the curve; in three tabs, Kick, Curve with the points of both curves as numbers, and Distortion, with seven factory presets, preset files and the randomizer.
- Cody Kick saves its curves with the project and in its presets, the randomizer draws them too unless their boxes are ticked, and the DAW learns when a curve changed, so it asks to save the project.

### Fixed

- On macOS, the preset list and other menus open at once and the window's animations play smoothly; before, they waited for the next movement of the mouse.
- Cody Reverb as a CLAP plugin loads in Bitwig: the names of the effect orders, e.g. "Reverb → Degrade → Flanger → Chorus → Distortion", no longer get cut in the middle of an arrow when the DAW leaves them too little room, which left Bitwig loading the plugin for good.
- The sliders tell the DAW where each change begins and ends, also after a mere click on a slider: before, a click left the change open, so the DAW saw the next slider's change end without a beginning and a new one begin inside the open one (in Bitwig "Plug-in misbehaving: Sent end parameter edit without a begin" and "Sent nested begin parameter edits").
