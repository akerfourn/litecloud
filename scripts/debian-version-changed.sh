#!/usr/bin/env bash
set -euo pipefail

base=$1
default_branch=$2

if [[ $base =~ ^0+$ ]]; then
    status=0
    base=$(git merge-base HEAD "refs/remotes/origin/$default_branch") || status=$?
    if (( status > 1 )); then
        exit "$status"
    fi
elif ! git cat-file -e "$base^{commit}" 2>/dev/null; then
    git fetch --no-tags origin "$base" >&2
fi

version_at() {
    local header
    header=$(git show "$1:debian/changelog") || return
    header=${header%%$'\n'*}
    if [[ $header =~ ^litecloud[[:blank:]]+\(([^\)]+)\)[[:blank:]] ]]; then
        printf '%s\n' "${BASH_REMATCH[1]}"
    else
        printf 'Invalid Debian changelog header at %s\n' "$1" >&2
        return 1
    fi
}

current_version=$(version_at HEAD)
previous_version=
if [[ -n $base ]] && git cat-file -e "$base:debian/changelog" 2>/dev/null; then
    previous_version=$(version_at "$base")
fi

if [[ $current_version == "$previous_version" ]]; then
    printf 'false\n'
else
    printf 'true\n'
fi
