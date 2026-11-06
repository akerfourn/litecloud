#!/bin/bash
set -euo pipefail
umask 077

if [[ ! -f /.litecloud-package-check || ${LITECLOUD_PACKAGE_CHECK:-} != isolated-container ]]; then
    echo 'This fixture replaces snap commands; run only in the disposable package check image.' >&2
    exit 1
fi

fixture=/tmp/litecloud-prepare-check
mkdir -m 700 "$fixture"
mkdir -p "$fixture/source/alice/files" "$fixture/source/empty/files" \
    "$fixture/source/orphan/files" "$fixture/source/appdata_fixture/files" /snap/bin
printf 'fixture marker\n' >"$fixture/source/.ncdata"
printf 'hello' >"$fixture/source/alice/files/note.txt"
printf 'fixture_\n' >"$fixture/prefix"
cat >"$fixture/accounts.jsonl" <<'JSON'
{"uid":"alice","password_hash":"1|$2y$10$N9qo8uLOickgx2ZMRZoMyeIjZAgcfl7p92ldGxad68LJZdL17lhWy","quota":"1.5 GB"}
{"uid":"empty","password_hash":"1|$2y$10$N9qo8uLOickgx2ZMRZoMyeIjZAgcfl7p92ldGxad68LJZdL17lhWy","quota":"none"}
{"uid":"unused","password_hash":"1|$2y$10$N9qo8uLOickgx2ZMRZoMyeIjZAgcfl7p92ldGxad68LJZdL17lhWy","quota":"none"}
JSON
cat >/snap/bin/nextcloud.occ <<'OCC'
#!/bin/bash
set -euo pipefail
case "$*" in
    'config:system:get datadirectory') echo /tmp/litecloud-prepare-check/source ;;
    'config:system:get dbname') echo nextcloud ;;
    'config:system:get dbtableprefix') cat /tmp/litecloud-prepare-check/prefix ;;
    *) exit 1 ;;
esac
OCC
cat >/snap/bin/nextcloud.mysql-client <<'MYSQL'
#!/bin/bash
set -euo pipefail
query=${*: -1}
[[ $1 == --database=nextcloud && $query == --execute=SELECT* ]]
[[ $query == *'FROM fixture_users AS u'* && $query == *'JOIN fixture_preferences AS p'* ]]
[[ $query == *"configkey = 'default_quota'"* && $query == *'LIMIT 1001;' ]]
printf 'read\n' >>/tmp/litecloud-prepare-check/queries
cat /tmp/litecloud-prepare-check/accounts.jsonl
MYSQL
chmod 755 /snap/bin/nextcloud.occ /snap/bin/nextcloud.mysql-client

source_hash=$(sha256sum "$fixture/source/alice/files/note.txt")
litecloud-nextcloud-prepare "$fixture/prepared" --fallback-quota-gib 100 >"$fixture/output.txt"
test "$(sha256sum "$fixture/source/alice/files/note.txt")" = "$source_hash"
test ! -e /var/lib/litecloud/data
test ! -e "$fixture/source/.litecloud-move.json"
python3 - <<'PY'
import json
from pathlib import Path

fixture = Path('/tmp/litecloud-prepare-check')
output = fixture / 'prepared'
mapping = json.loads((output / 'mapping.json').read_text())
assert [(user['source_user'], user['username'], user['quota']) for user in mapping['users']] == [
    ('alice', 'alice', 1610612736), ('empty', 'empty', 100 * 1024**3),
]
report = json.loads((output / 'report.json').read_text())
assert report['totals']['bytes'] == 5
assert report['preparation']['skipped'][0]['source_user'] == 'unused'
assert report['preparation']['unmapped_sources'] == ['orphan']
assert report['preparation']['fallback_quota_users'] == ['empty']
assert output.stat().st_mode & 0o777 == 0o700
for name in ['mapping.json', 'users.jsonl', 'report.json']:
    assert (output / name).stat().st_mode & 0o777 == 0o600
printed = (fixture / 'output.txt').read_text()
assert 'password_hash' not in printed and '$2y$' not in printed
assert '--dry-run --json' in printed
assert not list(Path('/root').glob('.litecloud-nextcloud-prepare.*'))
PY
before=$(sha256sum "$fixture/prepared/users.jsonl")
if litecloud-nextcloud-prepare "$fixture/prepared" --fallback-quota-gib 100 >"$fixture/refused.txt" 2>&1; then
    echo 'An existing preparation must not be overwritten.' >&2
    exit 1
fi
test "$(sha256sum "$fixture/prepared/users.jsonl")" = "$before"
printf 'fixture_; DROP DATABASE nextcloud;\n' >"$fixture/prefix"
if litecloud-nextcloud-prepare "$fixture/injected" --fallback-quota-gib 100 >"$fixture/refused.txt" 2>&1; then
    echo 'An invalid SQL identifier must be rejected before running MySQL.' >&2
    exit 1
fi
test "$(wc -l <"$fixture/queries")" = 1
test ! -e "$fixture/injected"
rm -f /snap/bin/nextcloud.occ /snap/bin/nextcloud.mysql-client
echo 'Automatic Nextcloud preparation checks passed with isolated snap command fixtures.'
