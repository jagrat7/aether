# Installation

## Requirements

- **Omarchy** 4.5 or later (`omarchy version` is checked at startup).
- **Rust** toolchain (`cargo`, Rust edition 2024) when building from source.
- Vulkan or OpenGL GPU driver (software CPU fallback is also supported by Rune).

## Build from Source

```bash
git clone https://github.com/omacom/aether.git
cd aether
make build
```

`make build` builds the release binary and atomically installs it to `build/bin/aether`.

To install system-wide (`/usr/local/bin/aether`, desktop entry, and icon):

```bash
make install
```

## Verify Installation

```bash
./build/bin/aether --version
./build/bin/aether --help
./build/bin/aether
```

## Agent Setup

Install the `aether` skill so agents know the CLI:

```bash
make install-skill   # links skills/aether into ~/.agents/skills and ~/.claude/skills
```

If the distro `aether` package is installed at `/usr/bin/aether`, install the CLI for your user without replacing it:

```bash
make install-local   # build, install the skill, and add ~/.local/bin/aether and ~/.local/bin/aether-studio
```

`~/.local/bin/aether` sends the studio's CLI commands (`themes`, `open`, `status`, `set`, `shift`, ...) to `build/bin/aether` and everything else, including the bare `aether` launcher and `--handle-url`, to `/usr/bin/aether`. `aether-studio` always runs the studio. `make build` updates both in place.
