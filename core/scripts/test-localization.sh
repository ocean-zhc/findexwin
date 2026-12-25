#!/bin/bash
# Verify translation catalogs and the resource lookup used by a packaged .app.
set -euo pipefail
repo_dir="$(cd "$(dirname "$0")/.." && pwd)"
test_dir="$(mktemp -d "${TMPDIR:-/tmp}/findex-localization.XXXXXX")"
trap 'rm -rf "$test_dir"' EXIT
app_dir="$test_dir/LocalizationCheck.app"
resource_dir="$app_dir/Contents/Resources/FindexCore_FindexApp.bundle"
mkdir -p "$app_dir/Contents/MacOS" "$resource_dir"
cp -R "$repo_dir/Sources/FindexApp/Resources/"* "$resource_dir/"
python3 - "$app_dir" <<'PY'
import json, pathlib, plistlib, re, subprocess, sys
app = pathlib.Path(sys.argv[1])
resources = app / 'Contents/Resources/FindexCore_FindexApp.bundle'
def read(path):
    return json.loads(subprocess.check_output(['plutil', '-convert', 'json', '-o', '-', str(path)]))
count = 0
formats = re.compile(r'%(?:\d+\$)?(?:lld|llu|ld|lu|lf|@|d|u|f|%)')
for english in (resources / 'en.lproj').glob('*.strings'):
    en = read(english)
    zh = read(resources / 'zh-Hans.lproj' / english.name)
    assert en.keys() == zh.keys(), f'{english.name}: mismatched keys'
    for key in en:
        assert zh[key], f'{english.name}: empty translation: {key}'
        assert formats.findall(en[key]) == formats.findall(zh[key]), f'{english.name}: format mismatch: {key}'
    count += len(en)
for path, info in [
    (app / 'Contents/Info.plist', {'CFBundleIdentifier':'com.findex.LocalizationCheck', 'CFBundleExecutable':'probe', 'CFBundlePackageType':'APPL'}),
    (resources / 'Info.plist', {'CFBundleIdentifier':'com.findex.LocalizationResources', 'CFBundleDevelopmentRegion':'en', 'CFBundlePackageType':'BNDL'})
]:
    path.write_bytes(plistlib.dumps(info))
print(f'PASS: {count} bilingual strings have matching keys and format arguments')
PY
swiftc -parse-as-library -swift-version 6 "$repo_dir/Sources/FindexApp/Localization.swift" \
  "$repo_dir/Tests/LocalizationTests/PackagedLookup.swift" -o "$app_dir/Contents/MacOS/probe"
"$app_dir/Contents/MacOS/probe"
# SwiftPM's native build emits zh-hans.lproj rather than the source spelling zh-Hans.lproj.
mv "$resource_dir/zh-Hans.lproj" "$resource_dir/chinese-lproj-tmp"
mv "$resource_dir/chinese-lproj-tmp" "$resource_dir/zh-hans.lproj"
"$app_dir/Contents/MacOS/probe"
