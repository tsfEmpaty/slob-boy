#!/usr/bin/env bash
set -euo pipefail

mode=$1
work=$(mktemp -d)
keychain="$work/identity.keychain-db"
cleanup() {
  if [[ -f "$keychain" ]]; then
    security delete-keychain "$keychain"
  fi
  rm -rf -- "$work"
}
trap cleanup EXIT

case "$mode" in
  developer-id)
    : "${DEVELOPER_ID_P12:?}" "${P12_PASSWORD:?}" "${APPLE_ID:?}" "${APPLE_TEAM_ID:?}" "${NOTARY_PASSWORD:?}"
    password=$(openssl rand -hex 24)
    security create-keychain -p "$password" "$keychain"
    security set-keychain-settings -lut 7200 "$keychain"
    security unlock-keychain -p "$password" "$keychain"
    printf '%s' "$DEVELOPER_ID_P12" | base64 -D > "$work/key.p12"
    security import "$work/key.p12" -P "$P12_PASSWORD" -k "$keychain" -T /usr/bin/codesign
    security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$password" "$keychain" >/dev/null
    identity=$(security find-identity -v -p codesigning "$keychain" |
      awk -v team="($APPLE_TEAM_ID)" '/Developer ID Application:/ && index($0,team) {print $2}')
    [[ "$identity" =~ ^[[:xdigit:]]{40}$ ]] || { echo 'Expected one Developer ID Application identity'; exit 1; }
    sign=(--keychain "$keychain" --sign "$identity" --timestamp)
    ;;
  adhoc) sign=(--sign -) ;;
  *) exit 2 ;;
esac

for target in ${TARGETS//,/ }; do
  out="dist/$target"
  app=$(find "$out" -maxdepth 1 -name '*.app' -print -quit)
  test -n "$app"
  arch=${target%%-*}
  if [[ "$arch" == aarch64 ]]; then arch=arm64; fi
  lipo "$app/Contents/MacOS/slob-boy" -verify_arch "$arch"
  if [[ "$mode" == developer-id ]]; then
    codesign --force "${sign[@]}" --options runtime "$app"
  else
    codesign --force --deep --sign - "$app"
  fi
  codesign --verify --deep --strict --verbose=2 "$app"

  stage="$work/$target"
  mkdir "$stage"
  ditto "$app" "$stage/Slob Boy.app"
  ln -s /Applications "$stage/Applications"
  dmg="$out/Slob Boy.dmg"
  hdiutil create -volname 'Slob Boy' -srcfolder "$stage" -ov -format UDZO "$dmg"
  if [[ "$mode" == developer-id ]]; then
    codesign --force "${sign[@]}" "$dmg"
    codesign --verify --strict "$dmg"
    xcrun notarytool submit "$dmg" --apple-id "$APPLE_ID" --team-id "$APPLE_TEAM_ID" \
      --password "$NOTARY_PASSWORD" --wait --output-format json > "$work/result.json"
    [[ "$(plutil -extract status raw "$work/result.json")" == Accepted ]]
    xcrun stapler staple "$dmg"
    xcrun stapler validate "$dmg"
  fi
done
