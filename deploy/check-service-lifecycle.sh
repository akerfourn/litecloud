#!/bin/bash
set -euo pipefail
umask 077

if [[ ! -f /.litecloud-package-check || ${LITECLOUD_PACKAGE_CHECK:-} != isolated-container ]]; then
    echo 'This check replaces systemctl and service policy in a disposable image only.' >&2
    exit 1
fi
if [[ -d /run/systemd/system ]]; then
    echo 'Run this check in a container without a running systemd manager.' >&2
    exit 1
fi

package=$1
fixture=/tmp/litecloud-service-check
mkdir -m 700 "$fixture"
mkdir "$fixture/bin"
cp -p /usr/sbin/policy-rc.d "$fixture/policy-rc.d"
mkdir -p /run/systemd/system
trap 'cp -p "$fixture/policy-rc.d" /usr/sbin/policy-rc.d; rmdir /run/systemd/system' EXIT
printf '#!/bin/sh\nexit 0\n' >/usr/sbin/policy-rc.d

# Only systemd I/O is simulated; dpkg, debhelper snippets and the Debian
# deb-systemd-invoke helper are the real installed programs.
cat >"$fixture/bin/systemctl" <<'SYSTEMCTL'
#!/bin/bash
set -euo pipefail
fixture=/tmp/litecloud-service-check
while [[ ${1:-} == --* ]]; do shift; done
action=${1:?Missing systemctl action}
shift
case "$action" in
    daemon-reload) ;;
    try-restart)
        [[ $* == litecloud.service ]]
        echo try-restart >>"$fixture/calls"
        if [[ -f $fixture/fail-restart ]]; then
            echo failed >"$fixture/state"
            exit 1
        fi
        if [[ $(cat "$fixture/state") == active ]]; then
            echo restarted >>"$fixture/calls"
        fi
        ;;
    stop)
        [[ $* == litecloud.service ]]
        echo stopped >>"$fixture/calls"
        echo inactive >"$fixture/state"
        ;;
    start|restart)
        echo "Unexpected unconditional $action" >&2
        exit 1
        ;;
    *) echo "unexpected-$action" >>"$fixture/calls"; exit 1 ;;
esac
SYSTEMCTL
chmod 755 "$fixture/bin/systemctl"
test_path="$fixture/bin:$PATH"
postinst=/var/lib/dpkg/info/litecloud.postinst
prerm=/var/lib/dpkg/info/litecloud.prerm
invoke_postinst() {
    PATH="$test_path" DPKG_MAINTSCRIPT_PACKAGE=litecloud DPKG_MAINTSCRIPT_NAME=postinst \
        "$postinst" "$@"
}
invoke_prerm() {
    PATH="$test_path" DPKG_MAINTSCRIPT_PACKAGE=litecloud DPKG_MAINTSCRIPT_NAME=prerm \
        "$prerm" "$@"
}
trap 'printf "Service lifecycle check failed at line %s\n" "$LINENO" >&2; cat "$fixture/calls" "$fixture/state" >&2' ERR

printf 'inactive\n' >"$fixture/state"
: >"$fixture/calls"
invoke_postinst configure ''
test ! -s "$fixture/calls"
test "$(cat "$fixture/state")" = inactive

printf 'active\n' >"$fixture/state"
: >"$fixture/calls"
invoke_prerm upgrade 99.0.0-1
test ! -s "$fixture/calls"
test "$(cat "$fixture/state")" = active

PATH="$test_path" dpkg -i "$package"
test "$(cat "$fixture/state")" = active
test "$(cat "$fixture/calls")" = $'try-restart\nrestarted'

# Previous packages stopped in the incoming preinst, not in the old prerm.
# Model that policy to verify the first upgrade to the new lifecycle too.
legacy="$fixture/legacy"
dpkg-deb --raw-extract "$package" "$legacy"
version=$(dpkg-deb --field "$package" Version)
sed -i "s/^Version:.*/Version: $version~legacy/" "$legacy/DEBIAN/control"
rm "$legacy/DEBIAN/prerm"
printf '#!/bin/sh\nset -e\ndeb-systemd-invoke stop litecloud.service\n' >"$legacy/DEBIAN/preinst"
printf '#!/bin/sh\nset -e\nexit 0\n' >"$legacy/DEBIAN/postinst"
chmod 755 "$legacy/DEBIAN/preinst" "$legacy/DEBIAN/postinst"
dpkg-deb --build --root-owner-group "$legacy" "$fixture/legacy.deb"
PATH="$test_path" dpkg --force-downgrade -i "$fixture/legacy.deb"
test "$(cat "$fixture/state")" = inactive
printf 'active\n' >"$fixture/state"
: >"$fixture/calls"
PATH="$test_path" dpkg -i "$package"
test "$(cat "$fixture/state")" = active
test "$(cat "$fixture/calls")" = $'try-restart\nrestarted'

printf 'inactive\n' >"$fixture/state"
: >"$fixture/calls"
PATH="$test_path" dpkg -i "$package"
test "$(cat "$fixture/state")" = inactive
test "$(cat "$fixture/calls")" = try-restart

# A deliberate stop is preserved even when starting at boot is enabled.
systemctl --root=/ enable litecloud
: >"$fixture/calls"
PATH="$test_path" dpkg -i "$package"
test "$(cat "$fixture/state")" = inactive
test "$(cat "$fixture/calls")" = try-restart
test "$(systemctl --root=/ is-enabled litecloud)" = enabled
systemctl --root=/ disable litecloud

printf 'active\n' >"$fixture/state"
: >"$fixture/calls"
printf '#!/bin/sh\nexit 101\n' >/usr/sbin/policy-rc.d
PATH="$test_path" dpkg -i "$package"
test "$(cat "$fixture/state")" = active
test ! -s "$fixture/calls"
printf '#!/bin/sh\nexit 0\n' >/usr/sbin/policy-rc.d

# A failing configuration must never reach the restart action.
: >"$fixture/calls"
chmod 755 /var/lib/litecloud
if invoke_postinst configure 0.3.0-1 >"$fixture/configuration-error" 2>&1; then
    echo 'An invalid data directory must fail configuration.' >&2
    exit 1
fi
chmod 700 /var/lib/litecloud
test ! -s "$fixture/calls"
test "$(cat "$fixture/state")" = active

# Restart errors must be visible to dpkg instead of reporting success.
touch "$fixture/fail-restart"
if invoke_postinst configure 0.3.0-1 >"$fixture/restart-error" 2>&1; then
    echo 'A failed restart must fail configuration.' >&2
    exit 1
fi
grep -q 'LiteCloud could not restart' "$fixture/restart-error"
rm "$fixture/fail-restart"

# Removal still stops the unit; an aborted upgrade does not start it.
printf 'active\n' >"$fixture/state"
: >"$fixture/calls"
invoke_prerm remove
test "$(cat "$fixture/state")" = inactive
test "$(cat "$fixture/calls")" = stopped
: >"$fixture/calls"
invoke_postinst abort-upgrade 0.3.0-1
test ! -s "$fixture/calls"

echo 'Service lifecycle checks passed: opt-in installation, conditional restart, policy and errors.'
