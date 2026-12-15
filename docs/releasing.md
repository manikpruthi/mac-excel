# Building and releasing Mac Excel

**GitHub Actions only.** Run compilation, build-producing checks and tests, and packaging through the manually dispatched [Mac Excel arm64 build](https://github.com/manikpruthi/mac-excel/actions/workflows/mac-excel-build.yml) workflow. Releases target Apple Silicon only.

Do not run Cargo builds, tests, checks, Clippy, or `cargo xtask ci`, `./build.sh`, or `./package.sh` on the Mini or MacBook. Do not fall back to a local build if CI is unavailable or fails. Ask before making any local-build exception. Local smoke testing means installing and opening the downloaded CI artifact, not compiling it.

## Manual GitHub Actions build

Open [Mac Excel arm64 build](https://github.com/manikpruthi/mac-excel/actions/workflows/mac-excel-build.yml)
in GitHub Actions, select **Run workflow** on `main`, and open the resulting run. The CLI equivalent
is `gh workflow run mac-excel-build.yml --ref main` with repository Actions write access.

The workflow runs `cargo xtask ci` on `ubuntu-24.04`. In parallel, `macos-15` runs the AppKit
menu, file ACL and sandbox tests natively, builds the arm64 release, and verifies the app and CLI architecture
and signatures. Both jobs use the pinned Rust and craft-fonts inputs. The macOS job uses Xcode 16.4,
limits Cargo to two jobs, and reuses its release build outputs for the native checks and packaging.

Download `MacExcel-<version>-macos-arm64` from **Artifacts** on the successful run. Open the
app ZIP inside the download to extract `Mac Excel.app`. The ad-hoc signed app requires local
Gatekeeper approval when macOS prompts. The artifact expires after seven days.

## Verify the downloaded app

Install and open the CI artifact on Apple Silicon for any manual UI checks. A failed run must be fixed and rerun on GitHub; it does not authorize a local build. Publishing a GitHub Release is a separate manual action.
