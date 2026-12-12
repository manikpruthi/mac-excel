#!/bin/bash
# Builds "Mac Excel.app" for Apple Silicon (arm64), ad-hoc signed, into
# $HOME/Library/Caches/MacExcelBuild. Usage: ./build.sh [debug|release]  (default: debug)
set -euo pipefail
cd "$(dirname "$0")"

APP_NAME="MacExcel"
BUNDLE_NAME="Mac Excel"
BUNDLE_ID="com.manikpruthi.mac-excel"
BUILD_DIR="${MAC_EXCEL_BUILD_DIR:-$HOME/Library/Caches/MacExcelBuild}"
APP="$BUILD_DIR/$BUNDLE_NAME.app"
MODE="${1:-debug}"

if [ "$MODE" = "release" ] || [ "$MODE" = "--release" ]; then
    PROFILE_ARGS=(--release)
    PROFILE_DIR="release"
else
    PROFILE_ARGS=()
    PROFILE_DIR="debug"
fi

VERSION="$(awk '/^\[/ { p = ($0 == "[workspace.package]"); next } p && $1 == "version" { gsub(/[" ]/, "", $3); print $3; exit }' Cargo.toml)"
SHORT_VERSION="${VERSION%%-*}"
export MACOSX_DEPLOYMENT_TARGET=11.0
export GRIDCRAFT_BUILD_SHA="${GRIDCRAFT_BUILD_SHA:-$(git rev-parse HEAD 2>/dev/null || echo unknown)}"
export GRIDCRAFT_BUILD_DATE="${GRIDCRAFT_BUILD_DATE:-$(date -u +%Y-%m-%d)}"

TARGET=aarch64-apple-darwin
rustup target list --installed | grep -qx "$TARGET" || rustup target add "$TARGET"

echo "Compiling $BUNDLE_NAME $VERSION for $TARGET ($MODE)…"
cargo build --locked ${PROFILE_ARGS[@]+"${PROFILE_ARGS[@]}"} -p gridcraft -p gridcraft-cli --target "$TARGET"

BIN_DIR="${CARGO_TARGET_DIR:-target}/$TARGET/$PROFILE_DIR"
for bin in "$BIN_DIR/gridcraft" "$BIN_DIR/gridcraft-cli"; do
    architectures="$(lipo -archs "$bin")"
    if [ "$architectures" != arm64 ]; then
        echo "Expected arm64 for $bin, found $architectures" >&2
        exit 1
    fi
    echo "$bin: $architectures"
done

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN_DIR/gridcraft" "$APP/Contents/MacOS/$APP_NAME"
cp "$BIN_DIR/gridcraft-cli" "$BUILD_DIR/mac-excel-cli"

cp assets/app-icon/mac-excel.icns "$APP/Contents/Resources/$APP_NAME.icns"
cp NOTICE ATTRIBUTION.md "$APP/Contents/Resources/"
if [ -n "${CRAFT_FONTS_DIR:-}" ]; then
    for license in "$CRAFT_FONTS_DIR"/fonts/*/OFL.txt; do
        if [ -f "$license" ]; then
            family="$(basename "$(dirname "$license")")"
            cp "$license" "$APP/Contents/Resources/OFL-$family.txt"
        fi
    done
fi
sed -e "s/@VERSION@/$VERSION/g" -e "s/@SHORT_VERSION@/$SHORT_VERSION/g" -e "s/@BUILD_SHA@/$GRIDCRAFT_BUILD_SHA/g" \
    -e "s#<string>GridCraft</string>#<string>$BUNDLE_NAME</string>#g" \
    -e "s#<string>ai.storyteller.gridcraft</string>#<string>$BUNDLE_ID</string>#" \
    packaging/macos/Info.plist.in >"$APP/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleExecutable $APP_NAME" -c "Set :CFBundleIconFile $APP_NAME" "$APP/Contents/Info.plist"
plutil -lint "$APP/Contents/Info.plist" >/dev/null
printf 'APPL????' >"$APP/Contents/PkgInfo"

codesign --force --sign - --options runtime --entitlements packaging/macos/entitlements.plist \
    --requirements "=designated => identifier \"$BUNDLE_ID\"" "$APP"
codesign --force --sign - "$BUILD_DIR/mac-excel-cli"
codesign --verify --strict "$APP"
codesign --verify --strict "$BUILD_DIR/mac-excel-cli"

touch "$BUILD_DIR/.metadata_never_index"
echo "Built $APP"
