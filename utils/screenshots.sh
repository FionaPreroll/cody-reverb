#!/usr/bin/env bash
# Takes screenshots of the plugins' windows, without a DAW and without a graphics card. Each plugin
# runs as a standalone program (screenshots/) on Xvfb, drawn by Mesa's software OpenGL; xdotool
# clicks through the tabs and opens the about window, and ImageMagick's import takes the pictures,
# in English and in German: Cody Reverb's as en-main.png and so on, Cody Cut's as en-cut-cuts.png
# and Cody Kick's as en-kick-kick.png and so on.
#
# Usage: utils/screenshots.sh [directory], by default target/screenshots.
# Needs the libraries and tools from: utils/install-linux-deps.sh --screenshots
# See Screenshots in docs/DEVELOPMENT.md.

set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
out=$(realpath -m "${1:-$root/target/screenshots}")

# Where the tabs and the about button are, in the window's logical pixels, for xdotool. They
# follow the header in crates/cody-gui/src/window.rs, whose tabs have a fixed width and start after
# the plugin's name: move them when it changes, the pictures show where the clicks went.
DETAILS_TAB=(287 18)
EQ_TAB=(391 18)
CUT_EFFECTS_TAB=(262 18)
KICK_CURVE_TAB=(270 18)
KICK_DISTORTION_TAB=(374 18)
ABOUT_BUTTON=(840 18)

# Outside Xvfb: prepare the copy of nih-plug, build the program and run this script again on Xvfb.
if [[ "${CODY_SCREENSHOTS_XVFB:-}" != 1 ]]; then
    # nih-plug's window asks for a framebuffer with sRGB, which Mesa's software rendering doesn't
    # offer under Xvfb. The programs build with a copy of nih-plug, at the commit the workspace
    # pins, that asks for one without; egui turns the sRGB conversion off anyway, so nothing else
    # changes. screenshots/Cargo.toml patches nih-plug with the copy.
    rev_of() { sed -n 's/^nih_plug = {.*rev = "\([0-9a-f]*\)".*/\1/p' "$1"; }
    rev=$(rev_of "$root/Cargo.toml")
    if [[ -z "$rev" || "$rev" != "$(rev_of "$root/screenshots/Cargo.toml")" ]]; then
        echo "screenshots/Cargo.toml must pin nih_plug to the same rev as Cargo.toml ($rev)." >&2
        exit 1
    fi
    copy="$root/screenshots/target/nih-plug"
    if [[ "$(cat "$copy/.cody-reverb-rev" 2>/dev/null)" != "$rev" ]]; then
        echo "Copying nih-plug $rev to $copy..."
        source=$(cargo metadata --manifest-path "$root/Cargo.toml" --format-version 1 --locked \
            | jq -r '.packages[] | select(.name == "nih_plug") | .manifest_path')
        rm -rf "$copy"
        mkdir -p "$(dirname "$copy")"
        cp -r "$(dirname "$source")" "$copy"
        editor="$copy/nih_plug_egui/src/editor.rs"
        if ! grep -q 'srgb: true,' "$editor"; then
            echo "$editor no longer asks for sRGB as expected: update utils/screenshots.sh." >&2
            exit 1
        fi
        sed -i 's/srgb: true,/srgb: false,/' "$editor"
        echo "$rev" >"$copy/.cody-reverb-rev"
    fi
    echo "Building the standalone programs..."
    # Not --locked: when the plugin's dependencies change, Cargo updates screenshots/Cargo.lock to
    # match, a change to commit.
    cargo build --manifest-path "$root/screenshots/Cargo.toml"
    mkdir -p "$out"
    CODY_SCREENSHOTS_XVFB=1 exec xvfb-run --auto-servernum \
        --server-args="-screen 0 1280x1024x24 -nolisten tcp" "$0" "$out"
fi

pid=
trap '[[ -n "$pid" ]] && kill "$pid" 2>/dev/null; true' EXIT

# Clicks at a point of the window and waits for egui to draw the result.
click() {
    xdotool mousemove --window "$window" "$1" "$2" click 1
    sleep 0.5
}

# Takes a picture of the window, once it is drawn: on a slow machine, e.g. in CI, Mesa's software
# OpenGL compiles its shaders for the first frames, and until then the window is black. Fails if
# it stays black for 60 seconds.
shoot() {
    local tries=0
    while :; do
        import -window "$window" "$out/$1.png"
        # The window's background is dark grey, about 0.08; black is 0.
        if [[ $(convert "$out/$1.png" -format '%[fx:mean>0.02]' info:) == 1 ]]; then
            break
        fi
        if ((++tries >= 120)); then
            echo "The window stayed black for $1, see $log." >&2
            exit 1
        fi
        sleep 0.5
    done
    echo "Wrote $out/$1.png"
}

# Takes the pictures of a plugin's window in both languages. Arguments: its program in
# screenshots/, the title of its window, then for each picture its name and the point to click
# before it, or - - for none.
pictures() {
    local program=$1 title=$2
    shift 2
    local shots=("$@")
    for lang in en de; do
        case "$lang" in
        en) locale=en_US.UTF-8 ;;
        de) locale=de_DE.UTF-8 ;;
        esac
        log="$out/$program-$lang.log"
        # The plugin takes its language from the locale, see cody_glue::system_lang.
        LC_ALL="$locale" LANG="$locale" "$root/screenshots/target/debug/$program" --backend dummy \
            >"$log" 2>&1 &
        pid=$!
        if ! window=$(timeout 30 xdotool search --sync --name "^$title\$" | head -n 1) \
            || [[ -z "$window" ]]; then
            echo "The window didn't open, see $log." >&2
            exit 1
        fi
        xdotool mousemove --window "$window" 4 600
        sleep 2
        set -- "${shots[@]}"
        while (($#)); do
            if [[ "$2" != - ]]; then
                click "$2" "$3"
                xdotool mousemove --window "$window" 4 600
                sleep 0.5
            fi
            shoot "$lang-$1"
            shift 3
        done
        kill "$pid"
        wait "$pid" 2>/dev/null || true
        pid=
    done
}

pictures cody-reverb-screenshots 'Cody Reverb' \
    main - - details "${DETAILS_TAB[@]}" eq "${EQ_TAB[@]}" about "${ABOUT_BUTTON[@]}"
pictures cody-cut-screenshots 'Cody Cut' \
    cut-cuts - - cut-effects "${CUT_EFFECTS_TAB[@]}" cut-about "${ABOUT_BUTTON[@]}"
pictures cody-kick-screenshots 'Cody Kick' \
    kick-kick - - kick-curve "${KICK_CURVE_TAB[@]}" kick-distortion "${KICK_DISTORTION_TAB[@]}" \
    kick-about "${ABOUT_BUTTON[@]}"
