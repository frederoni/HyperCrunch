# make install puts HyperCrunch.app in /Applications, where Spotlight finds it (macOS only).
# Install for your user only with: make install APPDIR=$HOME/Applications

APPDIR ?= /Applications
APP := $(APPDIR)/HyperCrunch.app

.PHONY: build run test install uninstall

build:
	cargo build --release

run:
	cargo run --release

test:
	cargo test

install: build
	mkdir -p "$(APP)/Contents/MacOS" "$(APP)/Contents/Resources"
	cp target/release/hypercrunch "$(APP)/Contents/MacOS/hypercrunch"
	cp macos/Info.plist "$(APP)/Contents/Info.plist"
	cp macos/HyperCrunch.icns "$(APP)/Contents/Resources/HyperCrunch.icns"
	codesign --force -s - "$(APP)"
	touch "$(APP)"
	mdimport "$(APP)"
	@echo "Installed $(APP)"

uninstall:
	rm -rf "$(APP)"
