#!/bin/sh
# Edits and saves a theme through the socket, with a throwaway folder as the home folder.
set -eu
aether=$(realpath "$1")
home=$(mktemp -d)
editor=
trap 'kill $editor 2>/dev/null || true; rm -rf "$home"' EXIT

theme=$home/.config/omarchy/themes/cream/colors.toml
mkdir -p "$(dirname "$theme")"
printf 'mode = "light"\nbackground = "#f5e2b9" # paper\naccent = "#9b6d00"\n' > "$theme"

run() { env -i HOME="$home" PATH=/usr/bin:/bin "$aether" "$@"; }
start() {
  env -i HOME="$home" PATH=/usr/bin:/bin "$aether" serve "$@" > "$home/log" 2>&1 &
  editor=$!
  tries=0
  until grep -q '^Editing' "$home/log"; do
    tries=$((tries + 1))
    [ $tries -lt 100 ] || { cat "$home/log"; exit 1; }
    sleep 0.1
  done
}

start cream
run set accent=#123456 > /dev/null
if run serve cream 2> /dev/null; then echo "a second editor opened"; exit 1; fi
kill -9 $editor
wait $editor 2> /dev/null || true

start
run status | grep -q 'light, draft (restored)'
run save > /dev/null
kill $editor
wait $editor

[ "$(cat "$theme")" = 'mode = "light"
background = "#f5e2b9" # paper
accent = "#123456"' ]
[ ! -e "$home/.config/aether/editor.sock" ]
echo "ok serve"
