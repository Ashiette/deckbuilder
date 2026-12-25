#!/usr/bin/env bash
# The version of a build made here: the latest version tag of git (v0.9.0-rc1 → 0.9.0-rc1), as GitHub's builds of
# that tag. Without tags at hand (GitHub fetches a single commit), the one written in tauri.conf.json.
cd "$(dirname "$0")/.."
tag=$(git describe --tags --abbrev=0 --match 'v[0-9]*' 2>/dev/null || true)
[ -n "$tag" ] && echo "${tag#v}" || node -p "require('./src-tauri/tauri.conf.json').version"
