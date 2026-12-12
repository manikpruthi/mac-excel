# Mac Excel workspace

- Run `cargo xtask ci` for portable checks. Use the Rust version in `rust-toolchain.toml` and the
  pinned fonts from `bash packaging/ci-fonts.sh <directory>`. Set `CRAFT_FONTS_DIR` to that absolute
  path and `CRAFT_FONTS_REQUIRED=1` for full font coverage. See [the build and release guide](docs/releasing.md).
- The **Mac Excel arm64 build** workflow runs only by manual dispatch from GitHub Actions or
  `gh workflow run mac-excel-build.yml --ref main`. It runs the workspace gate on `ubuntu-24.04`
  and runs native AppKit, file ACL and sandbox checks and the release build on Apple Silicon `macos-15`.
  The app is under **Artifacts** on the successful run as `MacExcel-<version>-macos-arm64` for seven days.
- Build the local arm64 DMG with `./package.sh` on an Apple Silicon Mac. Keep interactive macOS
  validation and any GitHub Release publication manual. Use `./build.sh` for a local debug app.
