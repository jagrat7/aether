# Aether in Blood

A rewrite of Aether's core and command line in [Blood](https://github.com/anomalyco/blood). The Rust app is still the one we ship; this grows beside it until it can take over.

| Part | State |
|---|---|
| Color math, shifts and audits | Done |
| Palettes from wallpapers, all 23 styles | Done |
| Finding and reading themes | Done |
| `aether` commands | Done. Editing commands need the Rust studio open. |
| Editor state, drafts, saving `colors.toml`, live preview | Not started |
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

The tests replay the recordings in `crates/aether-core/tests/fixtures`, which the Rust version passes too.

## Known differences from the Rust version

- It can't start the studio, so `launch` and `open` need it running.
- Many JPEG wallpapers give a different palette. The `zune-jpeg` 0.5.15 in `Cargo.lock` decodes some pixels a few levels off; Blood's decoder and `zune-jpeg` 0.5.17 both match libjpeg.
- A few wallpapers have equally common colors. Blood keeps their original order; Rust's order is arbitrary.
- 16-bit PNGs are read at 8 bits per channel, which can change a palette slightly.
- Palettes aren't cached on disk.
