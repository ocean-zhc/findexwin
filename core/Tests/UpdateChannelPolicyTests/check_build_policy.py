#!/usr/bin/env python3
"""Exercise build validation and emit the same cases for the Swift runtime gate."""

import base64
import importlib.util
import json
import os
from pathlib import Path
import plistlib
import subprocess
import sys
import tempfile

repo = Path(__file__).resolve().parents[2]
module_path = repo / "scripts/configure-updates.py"
spec = importlib.util.spec_from_file_location("update_policy", module_path)
policy = importlib.util.module_from_spec(spec)
spec.loader.exec_module(policy)
key = base64.b64encode(bytes(range(32))).decode()
valid = {
    "FindexUpdatesEnabled": True,
    "CFBundleIdentifier": "com.findex.app",
    "SUFeedURL": "https://updates.example.com/findex/appcast.xml",
    "SUPublicEDKey": key,
}
cases = []


def case(name, configured, **changes):
    info = dict(valid, **changes)
    cases.append({"name": name, "configured": configured, "info": info})
    env = {
        "FINDEX_UPDATES": "1",
        "BUNDLE_ID": info["CFBundleIdentifier"],
        "SPARKLE_FEED": info["SUFeedURL"],
        "SPARKLE_KEY": info["SUPublicEDKey"],
    }
    try:
        built = policy.configure({}, env)
    except ValueError:
        assert not configured, name
    else:
        assert configured and built["FindexUpdatesEnabled"], name


case("private channel", True)
case("custom github feed", True, SUFeedURL="https://raw.githubusercontent.com/ocean-zhc/findexmac/main/appcast.xml")
case("uppercase HTTPS", True, SUFeedURL="HTTPS://updates.example.com/appcast.xml")
case("missing feed", False, SUFeedURL="")
case("HTTP", False, SUFeedURL="http://updates.example.com/appcast.xml")
case("relative feed", False, SUFeedURL="/appcast.xml")
case("missing host", False, SUFeedURL="https:///appcast.xml")
case("URL whitespace", False, SUFeedURL="https://updates.example.com/a b.xml")
case("credentials", False, SUFeedURL="https://user:pass@updates.example.com/appcast.xml")
case("fragment", False, SUFeedURL="https://updates.example.com/appcast.xml#test")
case("empty fragment", False, SUFeedURL="https://updates.example.com/appcast.xml#")
case("invalid port", False, SUFeedURL="https://updates.example.com:999999/appcast.xml")
case("blank bundle id", False, CFBundleIdentifier="   ")
case("missing key", False, SUPublicEDKey="")
case("short key", False, SUPublicEDKey=base64.b64encode(bytes(31)).decode())
case("malformed key", False, SUPublicEDKey="!" * 44)
case("whitespace in key", False, SUPublicEDKey=key + "\n")

for flag in (None, False, "YES"):
    info = dict(valid)
    if flag is None:
        del info[policy.ENABLED_KEY]
    else:
        info[policy.ENABLED_KEY] = flag
    cases.append({"name": f"no opt-in: {flag}", "configured": False, "info": info})
cases.append({"name": "unbundled executable", "configured": False, "info": {}})

with (repo / "Resources/Info.plist").open("rb") as stream:
    default_info = plistlib.load(stream)
assert default_info["CFBundleIdentifier"] == "com.findex.app"
assert default_info[policy.ENABLED_KEY] is False
assert default_info["SUEnableAutomaticChecks"] is False
assert "SUFeedURL" not in default_info and "SUPublicEDKey" not in default_info

# Without explicit opt-in, inherited feed/key/defaults cannot reactivate updates.
inherited = dict(valid, SUEnableAutomaticChecks=True)
disabled = policy.configure(inherited, {"SPARKLE_FEED": valid["SUFeedURL"], "SPARKLE_KEY": key})
assert disabled[policy.ENABLED_KEY] is False and disabled["SUEnableAutomaticChecks"] is False
assert "SUFeedURL" not in disabled and "SUPublicEDKey" not in disabled
assert disabled["SUAllowsAutomaticUpdates"] is False
cases.append({"name": "default build strips inherited settings", "configured": False, "info": disabled})

try:
    policy.configure({}, {"FINDEX_UPDATES": "true"})
except ValueError:
    pass
else:
    raise AssertionError("Non-explicit opt-in accepted")

# Validation failures and --check must leave the source plist unchanged.
with tempfile.TemporaryDirectory(prefix="findex-update-policy-") as directory:
    path = Path(directory) / "Info.plist"
    before = plistlib.dumps(default_info)
    path.write_bytes(before)
    env = {k: v for k, v in os.environ.items() if k not in ("FINDEX_UPDATES", "SPARKLE_FEED", "SPARKLE_KEY", "BUNDLE_ID")}
    result = subprocess.run([sys.executable, str(module_path), str(path), "--check"], env=env, capture_output=True)
    assert result.returncode == 0 and path.read_bytes() == before
    env["FINDEX_UPDATES"] = "1"
    result = subprocess.run([sys.executable, str(module_path), str(path)], env=env, capture_output=True)
    assert result.returncode == 1 and path.read_bytes() == before
    env.update(SPARKLE_FEED=valid["SUFeedURL"], SPARKLE_KEY=key)
    result = subprocess.run([sys.executable, str(module_path), str(path)], env=env, capture_output=True)
    assert result.returncode == 0, result.stderr
    with path.open("rb") as stream:
        enabled = plistlib.load(stream)
    assert enabled[policy.ENABLED_KEY] is True and enabled["SUFeedURL"] == valid["SUFeedURL"]

Path(sys.argv[1]).write_text(json.dumps(cases))
print(f"Update channel build policy: {len(cases)} shared cases, safe defaults, and non-destructive validation passed")
