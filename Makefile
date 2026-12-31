.PHONY: all build test clippy package-macos package-linux clean

all: test build

test:
	cargo test

clippy:
	cargo clippy --all-targets

build:
	cargo build --release

package-macos: build
	bash scripts/package_macos.sh target/release/D406-Viewer

package-linux: build
	bash scripts/package_linux.sh target/release/D406-Viewer

clean:
	cargo clean
	rm -rf dist/
