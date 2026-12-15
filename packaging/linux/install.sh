#!/usr/bin/env sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
bin="${HOME}/.local/bin"
share="${XDG_DATA_HOME:-${HOME}/.local/share}"
mkdir -p "$bin" "$share/applications" "$share/icons/hicolor/64x64/apps"
install -m 755 "$here/pulsecontrol" "$bin/pulsecontrol"
install -m 644 "$here/PulseControl.png" "$share/icons/hicolor/64x64/apps/PulseControl.png"
# Desktop Entry Exec values need escaping for spaces and literal special characters.
case "$bin" in *'%'*|*'"'*|*'\'*|*'$'*|*'`'*) echo 'Unusual home path; create the desktop entry manually.'; exit 0;; esac
sed "s|^Exec=pulsecontrol$|Exec=\"$bin/pulsecontrol\"|" "$here/pulsecontrol.desktop" > "$share/applications/pulsecontrol.desktop"
printf 'Installed PulseControl at %s. Launch it from your application menu.\n' "$bin/pulsecontrol"
