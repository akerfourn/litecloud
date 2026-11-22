# Administration and two-factor authentication

[Français](fr/administration.md)

## Account profile

The profile at `/profile` shows the username, role and quota, and provides
two-factor authentication (2FA), device management and password changes. Open it
from the navigation or the account button. The profile and admin pages load on
demand.

## Assign an administrator

The web administration API requires an active account with the administrator
role, configured TOTP, and a browser session that completed 2FA. Assign or
remove the role only in the offline CLI. App passwords have no administrative
access.

```sh
sudo systemctl stop litecloud
sudo litecloud-admin users admin alice
sudo systemctl start litecloud
```

The role change revokes existing sessions. Sign in again, open the profile's
security section and enable 2FA. The Administration item then opens `/admin`.
Use `users admin alice --remove` to remove the role and retain the second
factor. With the service stopped, `users list` displays roles and TOTP status.

The admin page lists accounts and storage use, edits quotas and global
[preview thresholds](previews.md), and manages
[invitation and recovery links](account-links.md).

## Enable or disable 2FA

1. Open the security section of your profile and start 2FA setup with your
   current password.
2. Scan the QR code with a TOTP authenticator or enter the key manually. Use six
   digits and a 30-second period. The browser generates the QR code locally.
3. Enter a code from the authenticator to enable 2FA. Setup expires after ten
   minutes. Five incorrect codes require starting again with the password.
4. Save the ten one-time recovery codes privately. The page displays them once.
   They can substitute for the authenticator code during sign-in, paired with
   the account password.

Enabling 2FA replaces the current session cookie and revokes other sessions, app
passwords and public shares. Reauthorize Nextcloud clients as needed. Device
approval now requires a browser session authenticated with 2FA.

Sign-in prompts for the password and then a TOTP or unused recovery code. The
challenge expires after five minutes. A TOTP code accepted once cannot be
reused. Five incorrect codes lock 2FA verification for the account for five
minutes, including across sessions and restarts. Keep the server and phone
clocks in sync. The server accepts a one-period offset in either direction.

To disable 2FA, provide the password and a fresh authenticator code or an unused
recovery code. This signs out all sessions and revokes app passwords and public
links. Web administration becomes available again after reenrolling and signing
in with 2FA.

## Recover from a lost authenticator

If you lost both the authenticator and recovery codes, a server operator can run
the following offline command:

```sh
sudo systemctl stop litecloud
sudo litecloud-admin users reset-totp alice
sudo systemctl start litecloud
```

The command removes the second factor and recovery codes, revokes existing
access and keeps the password and files. Sign in with the password and set up a
new second factor. A password change alone preserves 2FA.

## Confirm administrative changes

Saving a quota, a preview threshold or the instance language, as well as
creating or revoking an account link, requires a fresh six-digit TOTP code.
Read-only views require only the authenticated admin session. A wrong code
clears the confirmation field while preserving edits. If you just used the
current code to sign in or confirm another action, wait for the next code.
Recovery codes are reserved for sign-in and recovery.

The browser sends `X-LiteCloud-Admin-Code` on admin writes alongside the session
and origin checks. Keep the header out of logs. Verification and the write share
a SQLite transaction, so only one concurrent request can use a code and a failed
write does not consume it. New admin writes should use
`mfa::confirmed_admin_action`. Failed confirmations use the same per-account
lockout as sign-in.
[RFC 6238](https://www.rfc-editor.org/rfc/rfc6238#section-5.2).

## Edit quotas

Use the edit action on an account to view its usage and change its quota in GiB,
without restarting the server. Fractions round to the nearest byte. The UI
limits values to integers JavaScript can represent exactly.

A decreased quota preserves existing files. New quota-checked operations use the
new limit. A transfer already admitted can finish under the old limit.

The quota bar shows files, trash and temporary transfers. A value prefixed with
`≈` is the last complete measurement while a refresh is pending. The refresh
button reads the cached values. [Storage usage](storage-usage.md).

## Change the instance language

In **Administration**, edit **Default instance language**, choose English or
French, and confirm with a fresh authenticator code. A new instance uses
English. Accounts set to **Instance default** inherit this setting. A signed-in
account's own language preference takes precedence and follows the user across
browsers.

Signed-out pages use the instance setting unless a language has been chosen on
that browser. Other open browsers pick up the new default when they reload.

## Secrets and backups

SQLite stores TOTP secrets encrypted with XChaCha20-Poly1305 and recovery codes
as account-bound hashes. The 32-byte key in `LITECLOUD_DATA_DIR/.mfa-key` also
encrypts public link secrets under a separate cryptographic context. Keep the
database and key together in private backups, even without 2FA. On Linux, keep
the key owned by the service account with mode 0600.

A missing key cannot be silently replaced when encrypted secrets exist. A
different key cannot recover existing secrets. A full [backup](backups.md)
includes the key. Restore verifies active TOTP secrets, keeps the roles and
factors, and revokes old access and pending setups. Keep QR codes, keys and
recovery codes private. Identity exports omit roles and 2FA data.

## Upgrade an existing instance

Before upgrading, preserve a recent, verified full backup. SQLite applies
migrations when the server opens it. Older binaries need the corresponding
pre-upgrade database and key, and the file state must agree with that database.

| First version | Schema | Change                            |
| ------------- | ------ | --------------------------------- |
| 0.6.0         | 3      | TOTP and administrator roles      |
| 0.7.0         | 4      | Folder size cache                 |
| 0.8.0         | 5–6    | Preview settings and usage totals |
| 0.9.0         | 7      | Invitation and recovery links     |
| 0.10.0        | 8      | Public file shares                |
| 0.12.0        | 9      | Instance and account language     |

With schema 3, existing accounts keep their sessions and can set up TOTP.
Administrator roles are assigned separately. With schema 9, existing accounts
inherit the instance language.

If the files are already backed up separately, the following optional metadata
snapshot saves SQLite, its key and package configuration in a new private
directory under `/root`. Adjust the data path for custom deployments.

```sh
sudo systemctl stop litecloud
sudo python3 - <<'PY'
import os
import pathlib
import shutil
import sqlite3
import tempfile

os.umask(0o077)
source = pathlib.Path('/var/lib/litecloud/data')
database = source / 'litecloud.sqlite3'
if not database.is_file():
    raise SystemExit('Database not found. Check the configured data directory.')
target = pathlib.Path(tempfile.mkdtemp(prefix='litecloud-pre-update-', dir='/root'))
with sqlite3.connect(database.as_uri() + '?mode=ro', uri=True) as original:
    with sqlite3.connect(target / 'litecloud.sqlite3') as saved:
        original.backup(saved)
        if saved.execute('PRAGMA quick_check').fetchone()[0] != 'ok':
            raise SystemExit('Database snapshot failed its integrity check.')
key = source / '.mfa-key'
if key.exists():
    shutil.copyfile(key, target / '.mfa-key')
shutil.copyfile('/etc/litecloud/litecloud.env', target / 'litecloud.env')
print('Metadata snapshot saved to', target)
PY
```

Once the backup succeeds, start the service again if you want the package to
restart it during the upgrade. Then follow the
[package upgrade procedure](deployment.md#upgrade-and-remove).
