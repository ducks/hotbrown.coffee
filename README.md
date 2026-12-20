# Hot Brown

Coffee go brrr. A single-operator roasting journal with a public site.

https://hotbrown.coffee/

## Repository layout

- src/, migrations/ and static/ contain the Rust application, SQLite schema and interface.
- tests/ and docs/ cover local workflows, exports and operations.
- public/ is the generated snapshot served by GitHub Pages. Run `make snapshot` to refresh it from the local journal. Review and commit the result with template changes. For direct publication from clean main, use `make deploy`. See docs/operations.md before replacing the archive.

## Roast register

Open /journal/ to compare records and /journal/edit/imports to preview ROEST batches. See docs/roasts.md.

Use /journal/#historical for the recovered notebook. See docs/roasts.md for the historical transport, preview, import and publication steps.

The apparatus register at /equipment/ links instruments to released records. See docs/apparatus.md for equipment registration, statistics and review.

## Start

Use Rust 1.94, a C toolchain for bundled SQLite, Make and Python 3. The optional Linux shell is available through `nix develop`. Run from this directory.

    make setup
    make dev

Open http://127.0.0.1:8787/ for the public site. Lab opens /journal/ for both visitors and the owner. On first use open /login and enter the one-time code from hotbrown.sqlite.setup-code, then choose your username and password. After login the same journal includes all batches and editing tools. Never expose it directly. Run make static for a public snapshot or set PUBLIC_ONLY=1 on a public-only server. See docs/operations.md.

Receive green coffee, log a roast, then open its HB number. Use Ground Truth after brewing and Roast Mortem to review. Deduct grams consumed explicitly, including tasting doses. Save a Brownprint to reuse settings and compare the next roast. To release a report, open Preview and publish, inspect the measurements, write the public text and publish. The public listener reflects the decision immediately. Withdrawal removes it from future responses. Copies already downloaded by visitors cannot be recalled.

## Development and releases

- `make help` lists targets. Use `make fmt`, `make lint`, `make test` or `make check` for all gates. Tests run against temporary files and loopback ports.
- `make screenshots` uses Chromium and an isolated test journal on port 19787.
- `make build` produces target/debug/hotbrown. Static resources and migration SQL are embedded. Rebuild after editing them. Runtime configuration and fonts are external.
- Cargo.toml owns the semantic version. Update Cargo.lock and CHANGELOG.md with it. Record the source revision, toolchain and platform when preparing releases. `make release-check` tests debug and optimized builds. `make release` also writes a native binary, docs archive and checksum under target/package. No tags, pushes or deployments. `make clean` removes build artifacts.
- Read docs/design.md for the specification, architecture, design decisions, implementation plan and roadmap. See docs/format.md and docs/operations.md for storage, hosting and recovery.

## Assets

The smooth HB monograms are static/mark.svg and static/mark-white.svg. brand.toml records the display treatment. Place the supplied TAN Dialogue Prologue regular and italic webfonts in fonts/regular.woff2 and fonts/italic.woff2 for local use. These files stay out of Git. GitHub Actions supplies both webfonts to the Pages deployment. Local checkouts without the files use a fallback.

static/htmx.min.js is HTMX 2.0.8, bundled locally under the Zero-Clause BSD license. See docs/htmx-license.txt.
