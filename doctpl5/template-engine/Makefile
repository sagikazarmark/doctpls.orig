# Makefile for template-engine
# Supports building for multiple platforms

.PHONY: all build release test clean install-targets help
.PHONY: build-linux-x64 build-linux-arm64 build-macos-x64 build-macos-arm64 build-windows
.PHONY: release-all

# Default target
all: build

# Development build
build:
	cargo build

# Release build (current platform)
release:
	cargo build --release

# Run tests
test:
	cargo test

# Clean build artifacts
clean:
	cargo clean

# Install cross-compilation targets
install-targets:
	rustup target add aarch64-apple-darwin
	rustup target add x86_64-apple-darwin
	rustup target add x86_64-unknown-linux-gnu
	rustup target add aarch64-unknown-linux-gnu
	rustup target add x86_64-pc-windows-gnu

# Platform-specific release builds
build-linux-x64:
	cargo build --release --target x86_64-unknown-linux-gnu

build-linux-arm64:
	cargo build --release --target aarch64-unknown-linux-gnu

build-macos-x64:
	cargo build --release --target x86_64-apple-darwin

build-macos-arm64:
	cargo build --release --target aarch64-apple-darwin

build-windows:
	cargo build --release --target x86_64-pc-windows-gnu

# Build all release targets (requires cross-compilation setup)
release-all: build-linux-x64 build-macos-x64 build-macos-arm64

# Package releases
DIST_DIR := dist
VERSION := $(shell grep '^version' Cargo.toml | head -1 | cut -d'"' -f2)

dist-linux-x64: build-linux-x64
	@mkdir -p $(DIST_DIR)
	cp target/x86_64-unknown-linux-gnu/release/template-engine $(DIST_DIR)/template-engine-$(VERSION)-linux-x64

dist-linux-arm64: build-linux-arm64
	@mkdir -p $(DIST_DIR)
	cp target/aarch64-unknown-linux-gnu/release/template-engine $(DIST_DIR)/template-engine-$(VERSION)-linux-arm64

dist-macos-x64: build-macos-x64
	@mkdir -p $(DIST_DIR)
	cp target/x86_64-apple-darwin/release/template-engine $(DIST_DIR)/template-engine-$(VERSION)-macos-x64

dist-macos-arm64: build-macos-arm64
	@mkdir -p $(DIST_DIR)
	cp target/aarch64-apple-darwin/release/template-engine $(DIST_DIR)/template-engine-$(VERSION)-macos-arm64

dist-windows: build-windows
	@mkdir -p $(DIST_DIR)
	cp target/x86_64-pc-windows-gnu/release/template-engine.exe $(DIST_DIR)/template-engine-$(VERSION)-windows-x64.exe

# Help
help:
	@echo "Template Engine Build Targets"
	@echo ""
	@echo "Development:"
	@echo "  make build          - Debug build for current platform"
	@echo "  make release        - Release build for current platform"
	@echo "  make test           - Run tests"
	@echo "  make clean          - Clean build artifacts"
	@echo ""
	@echo "Cross-compilation:"
	@echo "  make install-targets - Install rustup targets for cross-compilation"
	@echo "  make build-macos-arm64  - Build for macOS ARM64 (Apple Silicon)"
	@echo "  make build-macos-x64    - Build for macOS x86_64 (Intel)"
	@echo "  make build-linux-x64    - Build for Linux x86_64"
	@echo "  make build-linux-arm64  - Build for Linux ARM64"
	@echo "  make build-windows      - Build for Windows x86_64"
	@echo ""
	@echo "Distribution:"
	@echo "  make dist-macos-arm64   - Package macOS ARM64 binary"
	@echo "  make dist-macos-x64     - Package macOS x64 binary"
	@echo "  make dist-linux-x64     - Package Linux x64 binary"
	@echo "  make dist-windows       - Package Windows binary"
	@echo ""
	@echo "Note: Cross-compilation may require additional toolchains."
	@echo "      For best results, build on the target platform or use Docker/cross."
