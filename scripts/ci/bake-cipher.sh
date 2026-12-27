#!/usr/bin/env bash
# Put a snapshot of the community player-cipher registry into src-tauri/cipher_configs.json, which is
# compiled into the app. It only matters for a first run on a network that blocks the registry; the
# app refreshes it while running. Never fatal: a registry being down must not stop a release.
set -u
tmp="$(mktemp)"
for url in \
	https://raw.githubusercontent.com/MetrolistGroup/faraday/master/registry/player_configs.json \
	https://raw.githubusercontent.com/ZemerTeam/zemer-cipher/master/library/src/main/assets/player_configs.json; do
	if curl -fsSL --max-time 30 "$url" -o "$tmp" &&
		jq -e '(.players | objects | length) > 0' "$tmp" >/dev/null 2>&1; then
		cp "$tmp" src-tauri/cipher_configs.json
		echo "bundled $(jq '.players | length' "$tmp") player configs from $url"
		exit 0
	fi
	echo "::warning::player-cipher registry unusable: $url"
done
echo "::warning::no player-cipher registry reachable, shipping the empty table"
