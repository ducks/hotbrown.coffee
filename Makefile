.DEFAULT_GOAL := help
.PHONY: help setup dev preview import historical fmt lint test check build clean release-check release static screenshots snapshot deploy
help:
	@echo 'setup dev preview import historical fmt lint test check build clean release-check release static screenshots snapshot deploy'
setup: client
	cargo fetch --locked
dev: client
	cargo run --locked
fmt: client
	cargo fmt
lint: client
	cargo fmt -- --check
	cargo clippy --locked --all-targets -- -D warnings
build: client
	cargo build --locked
test: build
	cargo test --locked
	python3 tests/workflow.py
	python3 -B tests/imports.py
	python3 -B tests/historical.py
check: lint test
clean:
	cargo clean
release-check: check
	cargo build --release --locked
	target/release/hotbrown --version
	BIN=target/release/hotbrown python3 tests/workflow.py
	BIN=target/release/hotbrown python3 -B tests/imports.py
	BIN=target/release/hotbrown python3 -B tests/historical.py
release: release-check
	mkdir -p target/package
	tar -czf target/package/hotbrown.tar.gz README.md CHANGELOG.md docs -C target/release hotbrown
	cd target/package && tar tzf hotbrown.tar.gz && sha256sum hotbrown.tar.gz > SHA256SUMS && sha256sum -c SHA256SUMS
screenshots: build
	bash tests/screenshots.sh

.PHONY: verify-capture
verify-capture:
	python3 tests/verify_capture.py
client:
	@cd vendor && sha256sum -c SHA256SUMS && tar xzf roest-rs-20261217.0.0.crate
preview: build
	target/debug/hotbrown preview $(ARGS)
import: build
	target/debug/hotbrown import $(ARGS)

historical: build
	target/debug/hotbrown historical $(ARGS)

static: build
	target/debug/hotbrown static

# The tracked snapshot is the only input to Pages. Never stage application changes here.
snapshot: static
	test -f target/site/.hotbrown-export && test -f target/site/journal/index.html
	rsync -r --checksum --delete --exclude='/fonts/' --exclude='/.hotbrown-export' target/site/ public/

deploy:
	@test "$$(git branch --show-current)" = main || { echo 'Deploy from main'; exit 1; }
	@test -z "$$(git status --porcelain)" || { echo 'Commit or stash your changes before deployment'; exit 1; }
	git fetch origin main
	git merge-base --is-ancestor FETCH_HEAD HEAD
	$(MAKE) snapshot
	git add -A -- public
	@if ! git diff --cached --quiet; then git commit -m 'Update published laboratory archive' -- public; fi
	git -c 'credential.helper=!gh auth git-credential' push origin main
