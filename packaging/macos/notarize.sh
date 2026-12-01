#!/usr/bin/env bash
# Run only on an authorized signing host after Developer ID signing.
set -euo pipefail
if [[ $# != 2 ]]; then echo 'usage: notarize.sh <signed.dmg> <notarytool-keychain-profile>' >&2; exit 2; fi
xcrun notarytool submit "$1" --keychain-profile "$2" --wait
xcrun stapler staple "$1"
xcrun stapler validate "$1"
spctl --assess --type open --context context:primary-signature -vv "$1"
# Regenerate checksums and registry recipes after stapling; bytes have changed.
