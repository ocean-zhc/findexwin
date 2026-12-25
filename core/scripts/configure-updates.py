#!/usr/bin/env python3
"""Validate and write Findex's opt-in Sparkle update channel configuration."""

import argparse
import base64
import binascii
import os
from pathlib import Path
import plistlib
import sys
from urllib.parse import urlsplit

ENABLED_KEY = "FindexUpdatesEnabled"
DEFAULT_BUNDLE_ID = "com.findex.app"


def configure(info, env):
    result = dict(info)
    result["CFBundleIdentifier"] = env.get("BUNDLE_ID") or DEFAULT_BUNDLE_ID
    result[ENABLED_KEY] = False
    result["SUEnableAutomaticChecks"] = False
    result["SUAutomaticallyUpdate"] = False
    result["SUAllowsAutomaticUpdates"] = False
    result.pop("SUFeedURL", None)
    result.pop("SUPublicEDKey", None)
    opt_in = env.get("FINDEX_UPDATES", "0")
    if opt_in not in ("", "0", "1"):
        raise ValueError("FINDEX_UPDATES must be 0 or 1.")
    if opt_in != "1":
        return result

    bundle_id = result["CFBundleIdentifier"]
    if not bundle_id or bundle_id.strip() != bundle_id:
        raise ValueError("BUNDLE_ID must be non-empty without surrounding whitespace.")
    feed, key = env.get("SPARKLE_FEED", ""), env.get("SPARKLE_KEY", "")
    if not feed or any(c.isspace() or ord(c) < 32 or ord(c) == 127 for c in feed):
        raise ValueError("FINDEX_UPDATES=1 requires SPARKLE_FEED to be an absolute HTTPS URL.")
    try:
        parsed = urlsplit(feed)
        valid_url = (
            parsed.scheme.lower() == "https"
            and bool(parsed.hostname)
            and parsed.username is None
            and parsed.password is None
            and "#" not in feed
        )
        _ = parsed.port
    except ValueError:
        valid_url = False
    if not valid_url:
        raise ValueError("SPARKLE_FEED must be an absolute HTTPS URL without credentials or a fragment.")
    try:
        decoded = base64.b64decode(key, validate=True)
    except (ValueError, binascii.Error):
        decoded = b""
    if len(decoded) != 32 or base64.b64encode(decoded).decode() != key:
        raise ValueError("SPARKLE_KEY must be a valid 32-byte Ed25519 public key in Base64.")
    result[ENABLED_KEY] = True
    result["SUEnableAutomaticChecks"] = True
    result["SUFeedURL"] = feed
    result["SUPublicEDKey"] = key
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("plist", type=Path)
    parser.add_argument("--check", action="store_true", help="validate without modifying the plist")
    args = parser.parse_args()
    try:
        with args.plist.open("rb") as source:
            configured = configure(plistlib.load(source), os.environ)
        if not args.check:
            args.plist.write_bytes(plistlib.dumps(configured, sort_keys=False))
    except (OSError, ValueError, plistlib.InvalidFileException) as error:
        print(f"Update configuration: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
