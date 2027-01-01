#!/usr/bin/env bash
# Build the two GitHub ZIPs. See docs/DEVELOPMENT.md for Keychain setup.
set -euo pipefail
cd "$(dirname "$0")/.."
source tools/packaging.sh

: "${RSING_MACOS_IDENTITY:?Set RSING_MACOS_IDENTITY to a Developer ID Application certificate fingerprint}"
: "${RSING_NOTARY_PROFILE:?Set RSING_NOTARY_PROFILE to your notarytool Keychain profile}"
need security codesign xcrun ditto plutil spctl syspolicy_check
xcrun --find notarytool >/dev/null
xcrun --find stapler >/dev/null
identity="$RSING_MACOS_IDENTITY"
if ! security find-identity -v -p codesigning | awk -v id="$identity" '
    $2 == id && /"Developer ID Application: / { found=1 }
    END { exit !found }'; then
    echo "No valid Developer ID Application identity for this fingerprint." >&2
    exit 1
fi
profile="$RSING_NOTARY_PROFILE"
xcrun notarytool history --keychain-profile "$profile" >/dev/null

out="$packages/signed"
mkdir -p "$out"
work="$(mktemp -d "$out/.release.XXXXXXXX")"
trap 'rm -rf "$work"' EXIT
for arch in arm64 x64; do
    name="Dracanto-$version-macos-$arch"
    stage="$PWD/target/macos-build-$arch/stage/$name"
    tools/build-macos.sh "$arch" --stage-only
    mv "$stage" "$work/$name"
    app="$work/$name/Dracanto.app"
    sign=(codesign --force --sign "$identity" --timestamp --options runtime)
    "${sign[@]}" "$app"/Contents/Frameworks/*.dylib
    "${sign[@]}" --entitlements packaging/macos/DeveloperID.entitlements "$app"
    codesign --verify --deep --strict "$app"

    # Submit only the app. A successful upload alone does not mean acceptance.
    ditto -c -k --keepParent "$app" "$work/submit-$arch.zip"
    result="$PWD/target/macos-build-$arch/notary-result.json"
    xcrun notarytool submit "$work/submit-$arch.zip" --keychain-profile "$profile" \
        --wait --output-format json > "$result"
    cat "$result"
    if [[ $(plutil -extract status raw -o - "$result") != Accepted ]]; then
        echo "Apple did not accept $arch. See $result and notarytool log." >&2
        exit 1
    fi
    xcrun stapler staple "$app"

    # Check what players actually unpack, including the offline ticket.
    ditto -c -k --keepParent "$work/$name" "$work/$name.zip"
    ditto -x -k "$work/$name.zip" "$work/verify"
    unpacked="$work/verify/$name/Dracanto.app"
    codesign --verify --deep --strict "$unpacked"
    xcrun stapler validate "$unpacked"
    spctl --assess --type execute --verbose=4 "$unpacked"
    syspolicy_check distribution "$unpacked"
    (cd "$work" && sha256 "$name.zip" > "$name.zip.sha256")
done

# Leave any previous verified pair intact until both new archives pass.
mv "$work"/Dracanto-*.zip "$work"/Dracanto-*.zip.sha256 "$out/"
echo "Verified both macOS packages in $out"
