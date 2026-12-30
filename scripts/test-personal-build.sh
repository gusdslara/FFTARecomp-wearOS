#!/usr/bin/env bash
# build-with-rom.sh refuses what it must, and no personal file passes the release check.
# --build also makes a real APK (FFTA_TEST_ROM: any GBA ROM, it takes minutes).
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }
refuses() { # refuses "expected text" command...
    local want="$1"; shift
    if "$@" >"$TMP/out" 2>&1; then fail "accepted: $*"; fi
    grep -qF -- "$want" "$TMP/out" || { cat "$TMP/out" >&2; fail "no '$want' from: $*"; }
}
mkdir -p "$TMP/repo/AndroidPort/scripts"; cp "$ROOT/build-with-rom.sh" "$TMP/repo/"; cp "$ROOT/AndroidPort/scripts/engine.py" "$TMP/repo/AndroidPort/scripts/"
S="$TMP/repo/build-with-rom.sh"
# No game here: a made-up file stands in for the right ROM through the script's test hook.
printf 'the right one' >"$TMP/right.gba"
export FFTA_TEST_ROM_SHA256; FFTA_TEST_ROM_SHA256="$(sha256sum "$TMP/right.gba" | cut -d' ' -f1)"

refuses "no ROM found" bash "$S"
printf other >"$TMP/repo/a.gba"
refuses "is not an unmodified Final Fantasy Tactics Advance ROM" bash "$S"
cp "$TMP/right.gba" "$TMP/repo/b.GBA"
refuses "more than one ROM" bash "$S"
rm "$TMP/repo/a.gba"
refuses "JDK 17 or 21" env JAVA_HOME=/nonexistent bash "$S"
refuses "the Android SDK" env ANDROID_HOME=/nonexistent bash "$S"
refuses "--abi must be" bash "$S" --abi mips
refuses "unknown option" bash "$S" --publish

gate="$ROOT/scripts/check-no-game-data.sh"
zip_with() { (cd "$TMP" && rm -rf z z.apk && mkdir -p "z/$(dirname "$1")" && printf '%s' "$2" >"z/$1" && cd z && python3 -m zipfile -c ../z.apk .); }
zip_with lib/arm64-v8a/libmain.so "plain"; bash "$gate" "$TMP/z.apk" >/dev/null || fail "gate refused a clean package"
zip_with lib/arm64-v8a/librcg_game.so "x"; refuses "librcg_game.so" bash "$gate" "$TMP/z.apk"
zip_with lib/arm64-v8a/other.so "..RECOMP_PERSONAL_BUILD.."; refuses "marcador de build pessoal" bash "$gate" "$TMP/z.apk"
zip_with assets/rom.gba "x"; refuses "rom.gba" bash "$gate" "$TMP/z.apk"

if [[ "${1:-}" == --build ]]; then
    FFTA_TEST_ROM_SHA256="$(sha256sum "${FFTA_TEST_ROM:?}" | cut -d' ' -f1)"
    bash "$ROOT/build-with-rom.sh" --rom "$FFTA_TEST_ROM" --target "${2:-watch}" --abi "${3:-armeabi-v7a}"
    refuses "librcg_game.so" bash "$gate" "$ROOT"/personal/*-personal.apk
fi
echo "ok: personal build checks"
