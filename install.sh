#!/usr/bin/env bash
set -euo pipefail

fail() {
    echo "tt: $*" >&2
    exit 1
}

install_tt() {
    [[ $(uname -s) == Linux ]] || fail "This installer requires Linux."
    for tool in curl grep sha256sum; do
        command -v "$tool" >/dev/null || fail "Install $tool and try again."
    done

    repo=mikemasam/tt
    asset="tt-linux-$(uname -m)"
    release=$(curl -fsSL --proto '=https' "https://api.github.com/repos/$repo/releases/latest")
    # Read only the tag and asset fields. A missing digest must never
    # fall through to the checksum of the next asset.
    tag= name= digest=
    while IFS='"' read -r _ key _ value _; do
        case "$key" in
            tag_name) tag=$value ;;
            name) name=$value ;;
            digest)
                if [[ $name == "$asset" ]]; then
                    digest=$value
                fi
                name=
                ;;
        esac
    done < <(grep -oE '"(tag_name|name|digest)"[[:space:]]*:[[:space:]]*("[^"\\]*"|null)' <<< "$release")
    [[ $tag =~ ^v?[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "Invalid release tag."
    [[ $digest =~ ^sha256:[0-9a-f]{64}$ ]] || fail "No verified $asset available for $tag."

    bin="$HOME/.local/bin"
    mkdir -p "$bin"
    tmp=$(mktemp "$bin/.tt.XXXXXXXX")
    trap 'rm -f "$tmp"' EXIT

    echo "Downloading $asset ($tag)..."
    curl -fsSL --proto '=https' "https://github.com/$repo/releases/download/$tag/$asset" -o "$tmp"
    hash=$(sha256sum < "$tmp")
    [[ "sha256:${hash%% *}" == "$digest" ]] || fail "SHA-256 verification failed."

    chmod 755 "$tmp"
    [[ $("$tmp" --version) == "tt ${tag#v}" ]] || fail "The binary failed its version check."
    mv -fT "$tmp" "$bin/tt"
    echo "Installed tt ${tag#v} at $bin/tt"
    if [[ ":$PATH:" != *":$bin:"* ]]; then
        echo 'Add ~/.local/bin to PATH to run tt from any directory.'
        echo 'For this session, run: export PATH="$HOME/.local/bin:$PATH"'
    fi
}

install_tt
