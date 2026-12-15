# make install puts HyperCrunch.app in ~/Applications, where Spotlight finds it (macOS only).
# Install somewhere else with: make install APPDIR=/Applications

APPDIR ?= $(HOME)/Applications
APP := $(APPDIR)/HyperCrunch.app

.PHONY: build run test install uninstall

build:
	cargo build --release

run:
	cargo run --release

test:
	cargo test

install: build
	mkdir -p "$(APP)/Contents/MacOS"
	cp target/release/hypercrunch "$(APP)/Contents/MacOS/hypercrunch"
	cp macos/Info.plist "$(APP)/Contents/Info.plist"
	codesign --force -s - "$(APP)"
	mdimport "$(APP)"
	@echo "Installed $(APP)"

uninstall:
	rm -rf "$(APP)"
