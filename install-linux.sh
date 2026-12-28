#!/bin/bash
# Builds Pfadfinder and installs it for the current user, with its menu entry and icon.
set -eu
cd "$(dirname "$0")"
identifier=de.nick-friedrich.pfadfinder.native
binary=$HOME/.local/bin/pfadfinder-native
data=${XDG_DATA_HOME:-$HOME/.local/share}
entry=$data/applications/$identifier.desktop
cargo build --release --locked -p pfadfinder-native --target-dir target
install -Dm755 target/release/pfadfinder-native "$binary"
install -Dm644 icons/icon.svg "$data/icons/hicolor/scalable/apps/$identifier.svg"
install -Dm644 "native/linux/$identifier.desktop" "$entry"
# ~/.local/bin is not in every session's PATH, so point the entry at the binary itself.
sed -i "s|^Exec=.*|Exec=\"$binary\"|" "$entry"
echo "Installed $binary and $entry"
