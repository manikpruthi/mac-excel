#!/bin/bash
# Sign one exact, already-built personal app on GitHub's ephemeral macOS runner.
set -euo pipefail
umask 077
app="${1:?app path required}"
id="${2:?bundle identifier required}"
expected_sha1="${PERSONAL_MAC_SIGN_CERT_SHA1:?public signing certificate SHA-1 is required}"
[[ "${GITHUB_ACTIONS:-}" == true && "${RUNNER_ENVIRONMENT:-}" == github-hosted ]]
[[ "$id" =~ ^[a-zA-Z0-9.-]+$ && "$expected_sha1" =~ ^[0-9A-Fa-f]{40}$ ]]
[[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$app/Contents/Info.plist")" == "$id" ]]
codesign --verify --strict --deep "$app"
scratch="$(mktemp -d "${RUNNER_TEMP:?}/personal-sign.XXXXXXXX")"
keychain="$scratch/sign.keychain-db"
cleanup() {
    if [[ -f "$keychain" ]]; then
        security delete-keychain "$keychain" >/dev/null 2>&1 || true
    fi
    rm -rf "$scratch"
}
trap cleanup EXIT
: "${MAC_SIGN_P12:?missing GitHub signing archive secret}"
: "${MAC_SIGN_PASSWORD:?missing GitHub signing archive password}"
printf '%s' "$MAC_SIGN_P12" | base64 -D > "$scratch/sign.p12"
openssl pkcs12 -in "$scratch/sign.p12" -clcerts -nokeys \
    -passin env:MAC_SIGN_PASSWORD -out "$scratch/cert.pem"
[[ "$(grep -c '^-----BEGIN CERTIFICATE-----$' "$scratch/cert.pem")" == 1 ]]
leaf_sha1="$(openssl x509 -in "$scratch/cert.pem" -noout -fingerprint -sha1 | cut -d= -f2 | tr -d : | tr '[:lower:]' '[:upper:]')"
[[ "$leaf_sha1" == "$(printf '%s' "$expected_sha1" | tr '[:lower:]' '[:upper:]')" ]]
openssl x509 -in "$scratch/cert.pem" -noout -checkend 0 >/dev/null
keychain_password="$(openssl rand -hex 32)"
security create-keychain -p "$keychain_password" "$keychain"
security list-keychains -d user -s "$keychain"
security set-keychain-settings -lut 3600 "$keychain"
security unlock-keychain -p "$keychain_password" "$keychain"
security import "$scratch/sign.p12" -P "$MAC_SIGN_PASSWORD" \
    -k "$keychain" -T /usr/bin/codesign >/dev/null
unset MAC_SIGN_P12 MAC_SIGN_PASSWORD
rm -f "$scratch/sign.p12"
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$keychain_password" "$keychain" >/dev/null
security find-identity -p codesigning "$keychain" | grep -F "$leaf_sha1"
security find-certificate -p "$keychain" | openssl x509 -outform DER | shasum -a 256 | grep '^5f1e7b06c8837493ee66437c5dcba0b5daa6290f027fa93e85825b75fdd72f95 '
unset keychain_password
dr="identifier \"$id\" and certificate leaf = H\"$leaf_sha1\""
codesign --force --sign "$leaf_sha1" --keychain "$keychain" --timestamp=none \
    --preserve-metadata=identifier,entitlements,flags \
    --requirements "=designated => $dr" "$app"
codesign --verify --strict --deep -R "=$dr" "$app"
codesign -d -r- "$app"
dmg="${3:?output disk image required}"
volume="${4:?disk image volume name required}"
df -h "$scratch"
du -sh "$(dirname "$app")"
# Allow room for filesystem metadata even when source-size estimation is too small.
stage="$(dirname "$app")"
stage_kib="$(du -sk "$stage" | cut -f1)"
image_mib="$(( (stage_kib + 1023) / 1024 + 128 ))"
hdiutil create -srcfolder "$stage" -size "${image_mib}m" -fs HFS+ -format UDZO -volname "$volume" "$dmg" >/dev/null
codesign --force --timestamp=none --keychain "$keychain" --sign "$leaf_sha1" "$dmg"
codesign --verify --strict -R "=certificate leaf = H\"$leaf_sha1\"" "$dmg"
