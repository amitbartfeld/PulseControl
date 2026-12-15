#!/usr/bin/env sh
set -eu
share="${XDG_DATA_HOME:-${HOME}/.local/share}"
rm -f -- "$HOME/.local/bin/pulsecontrol" "$share/applications/pulsecontrol.desktop" "$share/icons/hicolor/64x64/apps/PulseControl.png" "${XDG_CONFIG_HOME:-$HOME/.config}/autostart/pulsecontrol.desktop"
printf 'PulseControl removed. Your preferences and rules were retained.\n'
