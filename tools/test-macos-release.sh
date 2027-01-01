#!/usr/bin/env bash
# Synthetic apps and fake Apple services. No keys, uploads or Rust builds.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/tools" "$tmp/bin"
cp tools/{release-macos,packaging}.sh "$tmp/tools/"
cd "$tmp"
export PATH="$tmp/bin:$PATH"
echo 'version = "1.2.3"' > Cargo.toml
cat > tools/build-macos.sh <<'BUILD'
#!/usr/bin/env bash
set -eu
test "$2" = --stage-only
app="target/macos-build-$1/stage/Dracanto-1.2.3-macos-$1/Dracanto.app"
mkdir -p "$app/Contents/Frameworks"
touch "$app/Contents/Frameworks/test.dylib"
BUILD
cat > bin/mock <<'MOCK'
#!/usr/bin/env bash
set -eu
echo "${0##*/} $*" >> calls
case "${0##*/} $1 $2" in
    security*) echo '1) ABC "Developer ID Application: Example (TEST)"' ;;
    'xcrun notarytool submit')
        status=Accepted
        if [[ $3 == *x64.zip ]]; then status=$RESULT; fi
        echo "{\"status\":\"$status\"}" ;;
    'xcrun stapler staple') touch "$3/ticket" ;;
    'xcrun stapler validate') test -f "$3/ticket" ;;
    syspolicy_check*) test "$RESULT" != Blocked ;;
esac
MOCK
chmod +x tools/build-macos.sh bin/mock
for tool in security xcrun codesign spctl syspolicy_check; do ln -s mock "bin/$tool"; done
unset RSING_MACOS_IDENTITY RSING_NOTARY_PROFILE
if tools/release-macos.sh 2>/dev/null; then exit 1; fi
export RSING_MACOS_IDENTITY=- RSING_NOTARY_PROFILE=example
if tools/release-macos.sh 2>/dev/null; then exit 1; fi
! grep -q '^xcrun notarytool submit' calls || exit 1
export RSING_MACOS_IDENTITY=ABC
out=target/packages/signed
for failure in Invalid Blocked; do
    if RESULT=$failure tools/release-macos.sh; then exit 1; fi
    test -z "$(ls -A "$out")"
done
RESULT=Accepted tools/release-macos.sh
for arch in arm64 x64; do
    (cd "$out" && shasum -a 256 -c "Dracanto-1.2.3-macos-$arch.zip.sha256")
done
grep -q 'codesign --force --sign ABC --timestamp --options runtime --entitlements' calls
grep -q 'xcrun notarytool submit .* --keychain-profile example --wait' calls
