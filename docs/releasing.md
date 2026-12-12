# Building and releasing Mac Excel

## Manual GitHub Actions build

Open [Mac Excel arm64 build](https://github.com/manikpruthi/mac-excel/actions/workflows/mac-excel-build.yml)
in GitHub Actions, select **Run workflow** on `main`, and open the resulting run. The CLI equivalent
is `gh workflow run mac-excel-build.yml --ref main` with repository Actions write access.

The workflow runs `cargo xtask ci` on `ubuntu-24.04`. After it passes, `macos-15` runs the AppKit
menu, file ACL and sandbox tests natively, builds the arm64 release, and verifies the app and CLI architecture
and signatures. Both jobs use the pinned Rust and craft-fonts inputs. The macOS job uses Xcode 16.4,
limits Cargo to two jobs, and reuses its release build outputs for the native checks and packaging.

Download `MacExcel-<version>-macos-arm64` from **Artifacts** on the successful run. Open the
app ZIP inside the download to extract `Mac Excel.app`. The ad-hoc signed app requires local
Gatekeeper approval when macOS prompts. The artifact expires after seven days.

## Local validation and DMG

For the workspace checks, install Rust via `rustup` and use the pinned toolchain and fonts:

```bash
rustup component add rustfmt clippy
rustup target add wasm32-unknown-unknown
export CRAFT_FONTS_DIR="$(mktemp -d)"
bash packaging/ci-fonts.sh "$CRAFT_FONTS_DIR"
export CRAFT_FONTS_REQUIRED=1
cargo xtask ci
```

For a local release build, continue on an Apple Silicon Mac with Xcode Command Line Tools:

1. Use `cargo xtask version set <version>` when bumping the release version. The source of truth is
   `[workspace.package] version` in `Cargo.toml`.
2. Run `./package.sh` to build the ad-hoc signed arm64 app and write `release/MacExcel-<version>.dmg`
   with an Applications link.
3. Open the DMG, install the app, and smoke-test it interactively, including first launch and opening
   and saving a workbook.
4. Publishing a GitHub Release is a separate manual action after local verification.

The other platform packaging scripts, including the GridCraft-branded macOS scripts under
`packaging/macos/`, are inherited from upstream.
