#!/bin/bash
# Test the build-time and runtime update gates without Sparkle, llama.cpp or a network connection.
set -euo pipefail
repo_dir="$(cd "$(dirname "$0")/.." && pwd)"
test_dir="$(mktemp -d "${TMPDIR:-/tmp}/findex-update-policy.XXXXXX")"
trap 'rm -rf "$test_dir"' EXIT
python3 "$repo_dir/Tests/UpdateChannelPolicyTests/check_build_policy.py" "$test_dir/cases.json"
swiftc -parse-as-library "$repo_dir/Sources/FindexApp/UpdateChannelPolicy.swift" \
  "$repo_dir/Tests/UpdateChannelPolicyTests/PolicyChecks.swift" -o "$test_dir/policy-checks"
"$test_dir/policy-checks" "$test_dir/cases.json"
