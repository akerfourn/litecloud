# Import local files from Nextcloud

[Français](fr/migration.md)

`migration import` copies selected accounts into a **new LiteCloud data
directory** with its own SQLite database and populated file index. It reads a
frozen Nextcloud data directory and can reuse supported password hashes from a
private export. `migration inspect` inventories the files read-only.

If local disk space is insufficient, see the Linux
[same-filesystem move](migration-without-copy.md) for journaled migration,
resumption and return of the current files to Nextcloud.

## Cutover and rollback

1. Verify an independent Nextcloud backup, including files, database and
   configuration needed to restore it.
2. Rehearse with a consistent offline copy and disposable accounts or files.
   Nextcloud can keep serving its own storage. The two apps use different
   indexes and directory layouts and require separate write access.
3. For the actual cutover, disconnect clients, stop Nextcloud writes, and hold a
   consistent source for the entire import. Use a fresh destination.
4. Verify and enable the imported accounts, then start LiteCloud. Retain the
   frozen Nextcloud state alongside its backup.

Each server has its own index and mutations. Nextcloud's
[`files:scan` command](https://docs.nextcloud.com/server/stable/admin_manual/occ_files.html)
rebuilds its view of disk state. Returning to the original installation requires
reconciling file creations, changes and deletions since cutover. Test client
sync against new file identities before connecting an existing sync folder.

## Prepare automatically from the Nextcloud snap

With Nextcloud still running, use the Debian package helper:

```sh
sudo litecloud-nextcloud-prepare /root/litecloud-preparation \
  --fallback-quota-gib 1024
```

The helper reads the snap data path, database and table prefix through `occ` and
reads local account metadata using the snap's MySQL client. It inventories file
metadata at reduced CPU and I/O priority. Select a new output directory outside
the source with an existing parent. The helper creates it in mode 0700 and
writes these files in mode 0600:

- `mapping.json` maps Nextcloud login names to the same LiteCloud names with
  quotas in bytes.
- `users.jsonl` contains supported password hashes for the selected accounts.
- `report.json` lists inventory totals and mismatches without password hashes or
  file names.

The helper selects accounts with ordinary `files` directories, including empty
ones. Review reports of accounts without local files and file directories
without matching accounts. Technical `appdata_*` directories are excluded.
Standard user and default quotas come from Nextcloud preferences. A finite quota
that is too small remains in the report and must be resolved before the move.
`--fallback-quota-gib 1024` supplies a 1 TiB quota only for users without a
finite quota. Without it, an unlimited quota requires an explicit choice.

Incompatible account names, hashes, links, detected encryption and exceeded
inventory limits stop preparation. Path diagnostics show the account, relative
path and failed rule with control characters escaped. The helper prints a
`migration move --dry-run` command. Use the standalone binary as root for that
command, since the report inputs and Nextcloud data have different owners from
the LiteCloud service. Keep the export private.

Preparation on an active source is an inventory. For the final move, make a
fresh preparation in a new directory after enabling maintenance mode and before
stopping the snap services. It captures recent changes to accounts and quotas.
The move validates the frozen source and inputs again. Integration tests use
simulated snap commands. Verify preparation against your snap installation.

## Specify accounts and quotas manually

Create a UTF-8 `mapping.json` file:

```json
{
  "users": [
    {
      "quota": 10737418240,
      "source_user": "old-username",
      "username": "alice"
    }
  ],
  "version": 1
}
```

`source_user` is both the Nextcloud directory name and the exported UID.
`username` is the LiteCloud login name. Quotas are in bytes. Zero quotas,
duplicates, unknown fields and unsupported versions are refused. A dry run
reports insufficient quotas. The import examines only the selected
`<source_user>/files` directories.

## Prepare password hashes

Supply a private `users.jsonl` file with one JSON object per line and one entry
per selected account. The fields are `uid`, `password_hash` and optional
`display_name`. Preserve the complete encoded hashes and keep the file in
mode 0600. The export is limited to 1 MiB and 1,000 accounts.

- `1|$2y$...` uses bcrypt with cost 10 to 14.
- `3|$argon2id$v=19$...` uses Argon2id with 19 to 64 MiB, 2 to 4 passes,
  parallelism 1 and a 32-byte hash.

These formats use the password directly, without the historical `passwordsalt`.
LiteCloud does not read or execute `config.php`. Other hash types, external
directory credentials and parameters outside these limits require a separate
account migration. See the
[Nextcloud hasher](https://github.com/nextcloud/server/blob/master/lib/private/Security/Hasher.php).

Accounts are imported inactive. Review who should have access before running
`users enable`. Nextcloud's MFA, session state, app passwords and other login
restrictions are outside the import. Accounts that require MFA can enroll in
[LiteCloud TOTP](administration.md#enable-or-disable-2fa).

The first successful web sign-in ordinarily replaces the legacy hash with the
LiteCloud Argon2id parameters in one transaction while retaining the password. A
password under the current minimum, or a bcrypt input of 72 bytes or more, keeps
its legacy hash until changed. This preserves bcrypt's truncation behavior.
Password verification is serialized.

## Dry run and import

Use a frozen source marked by `.ncdata` or `.ocdata`. The following example uses
the Debian wrapper and a private migration copy readable by the `litecloud`
service account:

```sh
sudo systemctl stop litecloud
sudo litecloud-admin migration inspect /migration/nextcloud /migration/mapping.json
sudo litecloud-admin migration import \
  /migration/nextcloud /migration/mapping.json /migration/users.jsonl \
  /var/lib/litecloud/data --dry-run
sudo litecloud-admin migration import \
  /migration/nextcloud /migration/mapping.json /migration/users.jsonl \
  /var/lib/litecloud/data
sudo litecloud-admin users list
sudo litecloud-admin users enable alice
sudo systemctl start litecloud
```

The destination must be new, with an existing writable parent, and outside the
source. The wrapper runs as the service account and retains the current
directory for relative paths. Use a private migration copy rather than opening
the permissions of the original storage. Give the service account ownership of
the copy's `users.jsonl`, mode 0600.

The standalone `litecloud-server` binary accepts the same commands. In a
development checkout, use
`npm run cargo -- run --locked -p litecloud-server --`. The inspect and import
commands use explicit paths and leave the current instance untouched. `--json`
reports per-account totals without hashes or file names.

The dry run reads metadata, checks paths, quotas, account mappings and hashes,
and leaves the filesystem unchanged. It does not reserve disk space. Import
copies in 64 KiB buffers, preserves file modification times and populates the
new SQLite index in one transaction. On ordinary failure it cleans only its new
destination. An abrupt stop leaves a marker preventing LiteCloud from using
partial data. Diagnose the interruption and retry into a fresh destination.

The index and inactive accounts already exist after import. Use
`users password alice` instead of `users enable alice` if you need to assign a
new password before making the account active. Create a
[LiteCloud backup](backups.md) after verification.

## Scope and limits

Import handles ordinary local files. It omits Nextcloud file IDs, shares,
favorites, external storage, team folders, trash, versions, calendars and
contacts. Reauthorize each client with a new LiteCloud app password.

Limits are 2,000 objects per directory, 100,000 per account, 32 levels and 1,024
bytes per path. Invalid names, symlinks, special files, unreadable metadata and
timestamps before 1970 fail the import. Unix accepts printable names, including
names with Windows-reserved characters. Windows hosts enforce Windows names.
Windows clients may reject a Unix name during sync. WebDAV requires backslashes
encoded as `%5C`. Absolute paths, dot components and control characters are
refused on all hosts.

A `files_encryption` marker at the root or in a selected account stops the
operation. With encryption or moved keys, obtain a decrypted export and verify
its contents independently. The importer copies bytes without validating the
content format.
[Nextcloud encryption documentation](https://docs.nextcloud.com/server/stable/admin_manual/configuration_files/encryption_configuration.html).
