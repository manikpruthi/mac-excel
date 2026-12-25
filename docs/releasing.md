# Building and releasing Mac Excel

**GitHub Actions only.** Run compilation, build-producing checks and tests, and packaging through the manually dispatched [Mac Excel arm64 build](https://github.com/manikpruthi/mac-excel/actions/workflows/mac-excel-build.yml) workflow. Releases target Apple Silicon only.

Do not run Cargo builds, tests, checks, Clippy, or `cargo xtask ci`, `./build.sh`, or `./package.sh` on the Mini or MacBook. Do not fall back to a local build if CI is unavailable or fails. Ask before making any local-build exception. Local smoke testing means installing and opening the downloaded CI artifact, not compiling it.

## Manual GitHub Actions build

Open [Mac Excel arm64 build](https://github.com/manikpruthi/mac-excel/actions/workflows/mac-excel-build.yml)
in GitHub Actions, select **Run workflow** on `main`, and open the resulting run. The CLI equivalent
is `gh workflow run mac-excel-build.yml --ref main` with repository Actions write access.

The workflow runs these jobs at the same time, all with the pinned Rust and craft-fonts inputs:

| Job | Runner | What it does |
|---|---|---|
| Portable checks: `lint` | `ubuntu-24.04` | Format, Clippy, assets, layers, parity, keytips |
| Portable checks: `test-ui`, `test-rest` | `ubuntu-24.04` | Every workspace test and doctest, in two halves |
| Portable checks: `wasm` | `ubuntu-24.04` | WebAssembly check |
| Native tests | `macos-15` | AppKit menu, file ACL and sandbox tests, in the test profile |
| Release app | `macos-15` | Builds the arm64 release; verifies the app and CLI architecture and signatures |

Together the portable parts cover every step of `cargo xtask ci`; keep the two in step. Compiled
dependencies are cached between runs, so the first run after a dependency change is slower. A new
run on the same branch cancels the one before it. The macOS jobs use Xcode 16.4.

`build.sh` records the macOS 15.5 SDK in the app, whatever Xcode builds it: AppKit chooses window
looks and behaviour from that number. It signs with the personal certificate when its private key is
in the keychain, and ad-hoc otherwise.

Download `MacExcel-<version>-macos-arm64` from **Artifacts** on the successful run. Open the
app ZIP inside the download to extract `Mac Excel.app`. The ad-hoc signed app requires local
Gatekeeper approval when macOS prompts. The artifact expires after seven days.

## Verify the downloaded app

Install and open the CI artifact on Apple Silicon for any manual UI checks. A failed run must be fixed and rerun on GitHub; it does not authorize a local build. Publishing a GitHub Release is a separate manual action.
