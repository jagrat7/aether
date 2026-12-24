.PHONY: build dev test clippy blood test-blood clean install install-skill install-local

build:
	cargo build --release -p aether-app
	mkdir -p build/bin
	cp target/release/aether build/bin/aether.new
	chmod 755 build/bin/aether.new
	mv -f build/bin/aether.new build/bin/aether

dev:
	cargo run -p aether-app

test:
	cargo test --workspace
	cargo clippy --workspace --all-targets -- -D warnings

clippy:
	cargo clippy --workspace --all-targets -- -D warnings

blood:
	mkdir -p build/bin
	cd blood && blood pkg fetch && blood build aether.main -o ../build/bin/aether-blood.new
	mv -f build/bin/aether-blood.new build/bin/aether-blood

test-blood:
	cd blood && blood pkg fetch && blood check && blood test --release
	$(MAKE) blood
	blood/serve_test.sh build/bin/aether-blood

install: build
	install -Dm755 build/bin/aether /usr/local/bin/aether
	install -Dm644 li.oever.aether.desktop /usr/local/share/applications/li.oever.aether.desktop
	install -Dm644 icon.png /usr/local/share/icons/hicolor/512x512/apps/aether.png

STUDIO := $(CURDIR)/build/bin/aether
DISTRO ?= /usr/bin/aether
LOCAL_BIN ?= $(HOME)/.local/bin
CLI_COMMANDS = $(shell sed -n '/pub const CLI_SUBCOMMANDS/,/\];/p' crates/aether-core/src/cli_cmd.rs | grep -o '"[a-z-]*"' | tr -d '"' | paste -sd'|')

install-local: build install-skill
	mkdir -p $(LOCAL_BIN)
	sed -e 's|@STUDIO@|$(STUDIO)|' -e 's|@DISTRO@|$(DISTRO)|' -e 's/@COMMANDS@/$(CLI_COMMANDS)/' scripts/aether-shim.in > $(LOCAL_BIN)/aether.new
	chmod 755 $(LOCAL_BIN)/aether.new
	mv -f $(LOCAL_BIN)/aether.new $(LOCAL_BIN)/aether
	ln -sfn $(STUDIO) $(LOCAL_BIN)/aether-studio

install-skill:
	mkdir -p $(HOME)/.agents/skills $(HOME)/.claude/skills
	ln -sfn $(CURDIR)/skills/aether $(HOME)/.agents/skills/aether
	ln -sfn ../../.agents/skills/aether $(HOME)/.claude/skills/aether

clean:
	rm -rf build/bin target
