# Aether in Blood

A rewrite of Aether's core and command line in [Blood](https://github.com/anomalyco/blood). The Rust app is still the one we ship; this grows beside it until it can take over.

| Part | State |
|---|---|
| Color math, shifts and audits | Done |
| Palettes from wallpapers, all 23 styles | Done |
| Finding and reading themes | Done |
| Editor: drafts, undo, variants, saving `colors.toml` and app files, live preview | Done |
| `aether` commands | Done. They work with this editor or the Rust studio, whichever is open. |
| Window | Blocked on Blood's `ui` package: [building it on Linux](https://github.com/anomalyco/blood/issues/229) and [custom shaders](https://github.com/anomalyco/blood/issues/3342) |

## Use it

You need Clang 16 or newer and Blood 0.0.20, the version `package.blood` pins.

```sh
make blood        # builds build/bin/aether-blood
make test-blood

build/bin/aether-blood themes
build/bin/aether-blood audit nord
build/bin/aether-blood extract wallpaper.jpg --mode sunset --headless
```

To edit a theme, open an editor in one terminal and run commands in another:

```sh
build/bin/aether-blood serve nord          # stays open until Ctrl+C

build/bin/aether-blood shift --group surfaces --lightness 0.03
build/bin/aether-blood undo
build/bin/aether-blood preview             # shows it on the desktop, --revert goes back
build/bin/aether-blood save --backup
```

It uses the same socket, lock and draft files as the Rust studio. Only one of the two can be open at a time, and unsaved work moves between them.

The tests replay recordings the Rust version made or passes: the ones in `crates/aether-core/tests/fixtures`, and `editor/recorded_session.json`. `serve_test.sh` edits and saves a theme through the real socket.

## Known differences from the Rust version

- There's no window, so `launch` and `open` need `serve` or the Rust studio running first.
- `undo` and `redo` are commands here. In the Rust studio they only work in the window.
- Changing a value only Omarchy reads, such as a border gradient, counts as unsaved work. Rust says "saved".
- A preview keeps the theme's cursor and selected-text colors. Rust leaves them out and lets Omarchy pick.
- Each edit is written to disk before the command returns. Rust writes 150 ms later, so a crash can lose the last edit.
- Many JPEG wallpapers give a different palette. The `zune-jpeg` 0.5.15 in `Cargo.lock` decodes some pixels a few levels off; Blood's decoder and `zune-jpeg` 0.5.17 both match libjpeg.
- A few wallpapers have equally common colors. Blood keeps their original order; Rust's order is arbitrary.
- 16-bit PNGs are read at 8 bits per channel, which can change a palette slightly.
- Palettes aren't cached on disk.
