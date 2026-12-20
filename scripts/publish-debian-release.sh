#!/usr/bin/env bash
set -euo pipefail

directory=$1
version=$(dpkg-parsechangelog --show-field Version)
application_version=${version%-*}
asset="litecloud_${version}_amd64.deb"
package="$directory/$asset"
tag="debian/$version"
commit=$(git rev-parse HEAD)

if [[ $(dpkg-deb --field "$package" Package) != litecloud ||
      $(dpkg-deb --field "$package" Version) != "$version" ||
      $(dpkg-deb --field "$package" Architecture) != amd64 ]]; then
    printf 'The artifact does not match the LiteCloud Debian release %s.\n' "$version" >&2
    exit 1
fi

remote_tag=$(git ls-remote origin "refs/tags/$tag" "refs/tags/$tag^{}" |
    awk '$2 ~ /\^\{\}$/ { peeled = $1; next } { ref = $1 } END { print (peeled ? peeled : ref) }')
if [[ -n $remote_tag && $remote_tag != "$commit" ]]; then
    printf 'Release tag %s already points to another commit.\n' "$tag" >&2
    exit 1
fi

if release=$(gh release view "$tag" --json isDraft,assets 2>/dev/null); then
    if [[ $remote_tag == "$commit" ]] &&
        jq -e --arg asset "$asset" '.isDraft == false and any(.assets[]; .name == $asset)' \
            <<< "$release" >/dev/null; then
        printf 'Release %s is already published.\n' "$tag"
        exit 0
    fi
    printf 'Release %s already exists but is incomplete. Check it before retrying.\n' "$tag" >&2
    exit 1
fi

if [[ $application_version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    notes="docs/releases/$version.md"
    if [[ ! -s $notes ]] || ! grep -q '[^[:space:]]' "$notes"; then
        printf 'Missing release notes for %s. Add %s.\n' "$version" "$notes" >&2
        exit 1
    fi
    release_options=(--latest)
else
    notes=$(mktemp)
    trap 'rm -f -- "$notes"' EXIT
    cat > "$notes" <<'NOTES'
Unstable build of LiteCloud for testing.

Version instable de LiteCloud destinée aux essais.
NOTES
    release_options=(--prerelease --latest=false)
fi

tag_options=(--target "$commit")
if [[ -n $remote_tag ]]; then
    tag_options=(--verify-tag)
fi

gh release create "$tag" "$package" --title "LiteCloud $version" --notes-file "$notes" \
    "${tag_options[@]}" "${release_options[@]}"
