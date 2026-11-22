# Backup and restore

[Français](fr/backups.md)

A full offline backup includes ordinary files, SQLite and the private key. An
account identity export is useful for index recovery and contains only identity
metadata.

## Create and verify a backup

Stop LiteCloud and use the data directory and system account of the service. The
exclusive instance lock prevents backups while the data directory is in use. The
standalone binary uses `LITECLOUD_DATA_DIR` or `data/` relative to its working
directory. In development, use
`npm run cargo -- run --locked -p litecloud-server --` as the command prefix.

```sh
litecloud-server backup create /backups/litecloud-snapshot
litecloud-server backup verify /backups/litecloud-snapshot
```

The parent must exist and be writable by the service account. Choose a new
destination outside the source. You can start the server once creation succeeds.
Verification reads the snapshot independently.

On a packaged Linux instance, run the equivalent commands with the wrapper:

```sh
sudo systemctl stop litecloud
sudo litecloud-admin backup create /backups/litecloud-snapshot
sudo systemctl start litecloud
sudo litecloud-admin backup verify /backups/litecloud-snapshot
```

Check each command's result. The package leaves scheduling and retention to the
operator. Keep a verified copy independent of the server.

## Snapshot format

```text
litecloud-snapshot/
  snapshot.json       format version, counters and manifest checksum
  manifest.sqlite3    paths, sizes, timestamps and SHA-256 checksums
  data/               full copy of LiteCloud storage
```

The copy includes SQLite and any WAL/SHM files, account files, trash, staged
uploads and `.mfa-key`. The root `.instance.lock` is excluded. Creation leaves
the source database and temporary files untouched.

Files are copied and hashed with a 64 KiB buffer. The manifest uses a 1 MiB
SQLite cache. Limits are two million objects, 40 levels, 2,048-byte paths and a
512 MiB manifest. Symlinks, special files and nonportable names are refused.
File timestamps retain the precision supported by the destination.

Creation writes `snapshot.json` last and cleans its reserved destination if an
ordinary error occurs. An abrupt stop can leave an incomplete copy.
`backup verify` checks the exact manifest entries, types, sizes and checksums
without writing to the backup. The checksums detect corruption. An operator who
can rewrite the entire backup can also regenerate them.

The backup is plaintext and uncompressed. Use private media and encrypt it
separately where needed. New destinations use mode 0700 and files mode 0600 on
Unix. On Windows they inherit the parent's ACLs. Keep snapshots outside the web
root.

## Restore

Choose a fresh destination with an existing parent. Existing destinations are
refused.

```sh
litecloud-server backup restore /backups/litecloud-snapshot /storage/litecloud-restored
```

Restore verifies the source before creating the destination and checks file
contents again while copying. It checks SQLite integrity, references and schema
compatibility. An ordinary failure removes the new destination and leaves the
source available.

The restored copy retains files, IDs, quotas, passwords, roles, enrolled second
factors and unused recovery codes. It checks the key against encrypted secrets
and revokes sessions, devices, pending logins and 2FA setups, invitation and
recovery links, and public shares and their temporary access. Sign in again,
reauthorize devices and regenerate links. Keep SQLite and `.mfa-key` together
even on instances without TOTP.
[Secrets and backups](administration.md#secrets-and-backups).

Under Linux, run the restore as the service account, then point
`LITECLOUD_DATA_DIR` to the restored directory before starting the service. Keep
the old storage separate while validating the restore. If restoring a manual
copy, run `users revoke-all` offline before startup to revoke old access. The
automatic revocation applies to `backup restore`.

## Script output

Each command supports `--json`. It reports `files`, `directories`, `bytes` and
`revoked_accesses` on one JSON line. The file counts describe the snapshot
before revocation. Errors return a nonzero exit code. Use the standalone binary
if a script parses stdout.

See [backup and recovery](architecture.md#backup-and-recovery) for recovering
the index if you have only the files and an identity export.
