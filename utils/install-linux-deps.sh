#!/usr/bin/env bash
# Installs the system libraries that the plugin's window will need to build on Linux: X11, XCB and
# OpenGL, which baseview and egui link to. CI runs it on Ubuntu; on other distributions, install
# the same libraries with their package manager. See Getting started in docs/DEVELOPMENT.md.

set -euo pipefail

packages=(
    libgl-dev
    libx11-dev
    libx11-xcb-dev
    libxcb1-dev
    libxcb-dri2-0-dev
    libxcb-icccm4-dev
    libxcursor-dev
    libxkbcommon-dev
)
if [ $# -gt 0 ]; then
    echo "Usage: $0" >&2
    exit 2
fi

sudo apt-get update
sudo apt-get install --yes --no-install-recommends "${packages[@]}"
