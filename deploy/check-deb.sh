#!/bin/bash
set -euo pipefail

# Run only in the disposable image built by Dockerfile.deb's check stage.
if [[ ! -f /.litecloud-package-check || ${LITECLOUD_PACKAGE_CHECK:-} != isolated-container ]]; then
    echo 'This check installs and purges packages; run the Docker check stage.' >&2
    exit 1
fi

package=$1
test -f "$package"
apt-get update -qq
apt-get install -y --no-install-recommends "$package"
version=$(dpkg-deb --field "$package" Version)
test "$(litecloud-server --version)" = "litecloud-server ${version%-*}"
test "$(stat -c '%U:%G:%a' /etc/litecloud/litecloud.env)" = root:root:600
test "$(stat -c '%U:%G:%a' /var/lib/litecloud)" = litecloud:litecloud:700
test "$(stat -c '%U:%G:%a' /var/lib/litecloud-migrations)" = root:root:700
test "$(id -u litecloud)" != 0
test ! -e /var/lib/litecloud/data
test "$(systemctl is-enabled litecloud || true)" = disabled
systemd-analyze verify /lib/systemd/system/litecloud.service
bash /check-service-lifecycle.sh "$package"
bash /check-nextcloud-prepare.sh

printf '%s\n' 'synthetic-package-password' | litecloud-admin users add fixture --password-stdin
litecloud-admin users admin fixture
litecloud-admin users list | grep -q fixture
test -f /var/lib/litecloud/data/litecloud.sqlite3
test "$(stat -c '%U:%G:%a' /var/lib/litecloud/data/.mfa-key)" = litecloud:litecloud:600
test -f /usr/share/litecloud/web/licenses/qrcode.txt
test -f /usr/share/litecloud/web/licenses/previews.txt
pdf_assets=(/usr/share/litecloud/web/assets/pdfjs-*)
test "${#pdf_assets[@]}" = 1
for resource in cmaps standard_fonts wasm iccs images; do
    directory="${pdf_assets[0]}/$resource"
    test -d "$directory"
    test -n "$(find "$directory" -type f -print -quit)"
done
test ! -e /data
test ! -e /root/data

litecloud-admin serve >/tmp/litecloud-check.log 2>&1 &
server=$!
trap 'kill "$server" 2>/dev/null || true; wait "$server" 2>/dev/null || true' EXIT
for attempt in {1..100}; do
    if curl --fail --silent http://127.0.0.1:8081/status.php >/tmp/status.json; then
        break
    fi
    kill -0 "$server"
    sleep 0.1
done
python3 - <<'PY'
import json
import urllib.request

with open('/tmp/status.json', encoding='utf-8') as status_file:
    assert json.load(status_file)['installed'] is True
with urllib.request.urlopen('http://127.0.0.1:8081/', timeout=5) as response:
    assert 'LiteCloud' in response.read().decode('utf-8')
request = urllib.request.Request(
    'http://127.0.0.1:8081/api/v1/auth/login',
    data=json.dumps({'username': 'fixture', 'password': 'synthetic-package-password'}).encode(),
    headers={'Content-Type': 'application/json', 'Origin': 'http://127.0.0.1:8081',
             'X-LiteCloud-Request': '1'},
)
with urllib.request.urlopen(request, timeout=10) as response:
    assert response.status == 200
    assert 'HttpOnly' in response.headers['Set-Cookie']
PY
kill -TERM "$server"
exit_status=0
wait "$server" || exit_status=$?
if [[ $exit_status != 0 && $exit_status != 143 ]]; then
    cat /tmp/litecloud-check.log >&2
    exit "$exit_status"
fi
trap - EXIT

sed -i 's|^LITECLOUD_PUBLIC_URL=.*|LITECLOUD_PUBLIC_URL=https://litecloud.example.com|' \
    /etc/litecloud/litecloud.env
certificate_directory=/etc/letsencrypt/live/litecloud.example.com
install -d -m 700 "$certificate_directory"
openssl req -x509 -newkey rsa:2048 -nodes -days 1 \
    -subj /CN=litecloud.example.com -addext subjectAltName=DNS:litecloud.example.com,IP:127.0.0.1 \
    -keyout "$certificate_directory/privkey.pem" \
    -out "$certificate_directory/fullchain.pem" >/dev/null 2>&1
chmod 600 "$certificate_directory/privkey.pem"
install -m 644 /usr/share/litecloud/examples/nginx-litecloud.conf /etc/nginx/conf.d/litecloud.conf
nginx -t
nginx
litecloud-admin serve >/tmp/litecloud-check.log 2>&1 &
server=$!
trap 'nginx -s quit; kill "$server" 2>/dev/null || true; wait "$server" 2>/dev/null || true' EXIT
python3 /check-proxy.py
nginx -s quit
kill -TERM "$server"
exit_status=0
wait "$server" || exit_status=$?
test "$exit_status" = 0 || test "$exit_status" = 143
trap - EXIT

printf '\n# synthetic local configuration\n' >>/etc/litecloud/litecloud.env
configuration=$(sha256sum /etc/litecloud/litecloud.env)
database=$(sha256sum /var/lib/litecloud/data/litecloud.sqlite3)
printf 'synthetic retained data\n' >/var/lib/litecloud/keep.txt
printf 'synthetic retained journal\n' >/var/lib/litecloud-migrations/keep.txt
dpkg -i "$package"
test "$(sha256sum /etc/litecloud/litecloud.env)" = "$configuration"
test "$(sha256sum /var/lib/litecloud/data/litecloud.sqlite3)" = "$database"
test "$(systemctl is-enabled litecloud || true)" = disabled
litecloud-admin users list | grep -q fixture
systemctl enable litecloud
test "$(systemctl is-enabled litecloud)" = enabled
upgrade_directory=/tmp/litecloud-check-upgrade
upgrade_package=/tmp/litecloud-check-upgrade.deb
dpkg-deb --raw-extract "$package" "$upgrade_directory"
sed -i "s/^Version:.*/Version: $version+check1/" "$upgrade_directory/DEBIAN/control"
printf '\n# synthetic upstream default\n' >>"$upgrade_directory/etc/litecloud/litecloud.env"
dpkg-deb --build --root-owner-group "$upgrade_directory" "$upgrade_package"
# CLI startup refreshes cached usage; compare the database immediately around the upgrade.
database=$(sha256sum /var/lib/litecloud/data/litecloud.sqlite3)
dpkg --force-confold -i "$upgrade_package"
test "$(dpkg-query -W -f='${Version}' litecloud)" = "$version+check1"
test "$(sha256sum /etc/litecloud/litecloud.env)" = "$configuration"
test "$(sha256sum /var/lib/litecloud/data/litecloud.sqlite3)" = "$database"
test "$(systemctl is-enabled litecloud)" = enabled
apt-get remove -y litecloud
test -f /etc/litecloud/litecloud.env
test -f /var/lib/litecloud/data/litecloud.sqlite3
apt-get purge -y litecloud
test ! -e /etc/litecloud/litecloud.env
test -f /var/lib/litecloud/data/litecloud.sqlite3
test "$(cat /var/lib/litecloud/keep.txt)" = 'synthetic retained data'
test "$(cat /var/lib/litecloud-migrations/keep.txt)" = 'synthetic retained journal'
id litecloud >/dev/null
echo 'Debian installation, HTTP, reinstallation, upgrade, removal and purge checks passed.'
