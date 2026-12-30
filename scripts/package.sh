#!/bin/sh
# Builds the app for both kinds of Mac, ready to publish, in dist/.
#
#   scripts/package.sh
#
# SIGN_IDENTITY   a "Developer ID Application: …" certificate in the keychain. Without it the app
#                 is signed ad hoc, and macOS warns when it is first opened.
# NOTARY_PROFILE  credentials stored with `xcrun notarytool store-credentials`; needs SIGN_IDENTITY.
set -eu
cd "$(dirname "$0")/.."
version=$(plutil -extract version raw nsh.json)
rm -rf dist
nsh package --target macos --arch universal --sign "${SIGN_IDENTITY:--}" --out dist
cd dist
if [ -n "${NOTARY_PROFILE:-}" ]; then
    ditto -c -k --keepParent Tunnelhand.app notarize.zip
    xcrun notarytool submit notarize.zip --keychain-profile "$NOTARY_PROFILE" --wait
    xcrun stapler staple Tunnelhand.app
    rm notarize.zip
    # The update archives were made before the app was notarized.
    for archive in *.tar.gz; do tar -czf "$archive" Tunnelhand.app; done
fi
codesign --verify --deep --strict Tunnelhand.app
ditto -c -k --keepParent Tunnelhand.app "Tunnelhand-$version.zip"
shasum -a 256 *.zip *.tar.gz > SHA256SUMS.txt
cat SHA256SUMS.txt
