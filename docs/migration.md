# Import local files from Nextcloud

[Français](fr/migration.md)

LiteCloud can migrate ordinary files from each selected Nextcloud account's
`files/` directory. It creates its own accounts, SQLite database and file index.
Compatible local password hashes can be carried over.

## Choose how to migrate

| Method                                                  | When to use it                                                                                                                                                                                        |
| ------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Copy with `migration import`                            | You have room for a second working copy and want to leave the original files in Nextcloud's data directory.                                                                                           |
| [Move with `migration move`](migration-without-copy.md) | The services run on Linux, their data directories share a local filesystem, and you lack room for another working copy. The command moves the directories and records how to resume or undo the move. |

Both methods require a separate, verified backup of Nextcloud's files, database
and configuration. Keep it outside the working data directory. If you use the
snap, its `nextcloud.export` helper can export those components. Save the TLS
certificates and reverse proxy configuration separately if you need them for
recovery.
[Nextcloud snap export guide](https://github.com/nextcloud-snap/nextcloud-snap/wiki/Export-and-Import).

The copy procedure below uses the [Debian package](deployment.md) and the
default LiteCloud data directory, `/var/lib/litecloud/data`. If you already
started LiteCloud or ran `users add`, use a fresh path and set
`LITECLOUD_DATA_DIR` to that path before activation. Keep a rehearsal on a
separate data directory and, if using HTTPS, a distinct hostname.

## Prepare automatically from the Nextcloud snap

Run the preparation while Nextcloud and its database are available. It reads the
snap's local accounts and quotas and inventories file metadata. An inventory
taken while people are using Nextcloud is useful for rehearsal. Run it again in
a new directory when you cut over.

```sh
sudo nextcloud.occ status
sudo nextcloud.occ config:system:get datadirectory
sudo snap services nextcloud

PREPARATION=/root/litecloud-preparation-test
sudo litecloud-nextcloud-prepare "$PREPARATION" --fallback-quota-gib 1024
sudo python3 -m json.tool "$PREPARATION/report.json"
```

Choose a new output directory outside Nextcloud's data directory. The helper
creates it with mode 0700 and creates three files with mode 0600:

| File           | What to check                                                                                                                |
| -------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| `mapping.json` | The selected Nextcloud login names, matching LiteCloud login names and quotas in bytes. Review who should migrate.           |
| `users.jsonl`  | The selected accounts' password hashes. Keep this file private and out of logs and tickets.                                  |
| `report.json`  | The file counts, logical byte totals and account mismatches. It contains account names but no password hashes or file names. |

In the report, check `users` and `totals.bytes` to estimate the size of the
copy. Any nonzero `quotas_exceeded` or per-account `quota_exceeded: true` needs
a quota decision before migration. Review `preparation.skipped` for accounts
with no local `files/` directory, `preparation.unmapped_sources` for directories
with no exported account, and `preparation.fallback_quota_users` for users who
received the fallback quota. Empty `files/` directories are eligible. Entries
such as `appdata_*` are technical directories and are skipped.

`--fallback-quota-gib 1024` sets a 1 TiB cap for accounts with no finite quota.
Choose a value that suits your installation. The option leaves existing finite
quotas in place and reserves no disk space. If Nextcloud has a finite default
quota, the helper uses that for users who inherit it. The helper reads the
standard `files/quota` and `files/default_quota` preferences. Review any limits
normally supplied by other Nextcloud apps.

The helper prints an example `migration move --dry-run` command. Use that
command only for the [in-place move](migration-without-copy.md). For a copy, use
the import commands below. The helper's automated tests simulate the snap
commands. Check the report against your own installation before cutover.

## Specify accounts and quotas manually

For an installation other than the snap, or to select or rename accounts,
prepare a UTF-8 `mapping.json` file. You can also edit a private working copy of
the mapping the helper generated.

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

`source_user` is the Nextcloud UID and the parent directory of `files/`.
`username` is the LiteCloud login name. Use up to 64 lowercase letters, digits,
periods, hyphens or underscores, and set a positive quota in bytes.
`10737418240` bytes is 10 GiB. Each selected source and destination login must
be unique. `migration inspect` walks only the selected local directories, so
check for accounts missing from the mapping.

A compatible password export is still required for every selected account. A
manual mapping can rename accounts and adjust quotas. It cannot make a password
hash from an external identity provider usable on LiteCloud.

## Prepare password hashes

Supply a private `users.jsonl` file with one JSON object per line and one entry
per selected UID. The fields are `uid`, `password_hash` and optionally
`display_name`. Preserve the complete hash including its Nextcloud prefix. The
file is limited to 1 MiB and 1,000 account records. On Linux, use mode 0600 and
ownership matching the account that will run the import.

- `1|$2y$...` uses bcrypt with cost 10 to 14.
- `3|$argon2id$v=19$...` uses Argon2id with 19 to 64 MiB, two to four passes,
  parallelism of one and a 32-byte hash.

The compatible Nextcloud formats hash the password directly. Other formats and
parameters are rejected. LiteCloud reads the export files and the data
directory.
[Nextcloud password hasher](https://github.com/nextcloud/server/blob/master/lib/private/Security/Hasher.php).

The first successful web sign-in normally replaces the imported hash with
LiteCloud's Argon2id parameters and keeps the password. A password below the
current minimum, or a bcrypt input of 72 bytes or more, keeps its original hash
until the user changes it.

## Dry run and import

### Obtain a consistent source

For a rehearsal, use a frozen copy with sample accounts or files. Nextcloud can
remain online with its own data. For the final copy, block Nextcloud client
traffic and stop any other processes writing into its data directory. With the
snap, enable maintenance mode, regenerate the preparation files while the
database is up, and then stop the snap:

```sh
sudo nextcloud.occ maintenance:mode --on
PREPARATION=/root/litecloud-preparation-final
sudo litecloud-nextcloud-prepare "$PREPARATION" --fallback-quota-gib 1024
sudo python3 -m json.tool "$PREPARATION/report.json"
sudo snap stop --disable nextcloud
sudo snap services nextcloud
```

Check each command before continuing. For a different Nextcloud installation,
use its own method to stop the web service and background jobs. If you use
`nextcloud.export` for the final backup, run it before these commands while the
snap still runs and client access is already blocked. The helper manages
maintenance mode itself. If your backup method uses an offline snapshot, take it
after stopping the services. Keep the source frozen until the import finishes.
[Nextcloud maintenance commands](https://docs.nextcloud.com/server/stable/admin_manual/occ_system.html),
[Snap service controls](https://snapcraft.io/docs/how-to-guides/manage-snaps/control-services/).

### Make the inputs readable by LiteCloud

The example uses `/srv/migration/nextcloud-data`, a frozen snapshot or private
working copy whose directories and files are already readable by `litecloud`. It
must contain the original `.ncdata` or `.ocdata` marker alongside the accounts'
directories. If the live snap directory is private to Nextcloud, arrange read
access on the separate copy or snapshot. Keep the live snap directory's
ownership and permissions intact. Budget room for a working copy if taking one
in addition to the destination.

Set `SOURCE=/srv/migration/nextcloud-data` if you already have a readable
snapshot or working copy. Otherwise, you can make a private working copy as
shown below. Set `NEXTCLOUD_DATA` to the exact data directory reported by
`nextcloud.occ config:system:get datadirectory` before shutting down the snap.
With Nextcloud stopped, check there is room for both the working copy and the
imported storage, then run these commands. The example requires `rsync`.

```sh
SOURCE=$(sudo mktemp -d /var/lib/litecloud/nextcloud-source.XXXXXX)
sudo rsync -a --chown=litecloud:litecloud -- "${NEXTCLOUD_DATA:?set the source path}/" "${SOURCE:?working directory missing}/"
sudo chmod 0700 "$SOURCE"
```

Check that the copy completed before using it. Keep `SOURCE` set to the path you
will actually import in the following commands.

The snap helper writes the exports under `/root` in this example. Copy the
mapping and hashes into a private staging directory for the service account.
Review the mapping and adjust it if needed before copying it. Run the examples
in the same shell so that the variables remain set and adapt the paths for your
installation.

```sh
PREPARATION=/root/litecloud-preparation-final
DESTINATION=/var/lib/litecloud/data

sudo systemctl stop litecloud
INPUTS=$(sudo mktemp -d /var/lib/litecloud/import-inputs.XXXXXX)
sudo install -o litecloud -g litecloud -m 600 \
  "$PREPARATION/mapping.json" "$PREPARATION/users.jsonl" "$INPUTS/"
sudo chown litecloud:litecloud "$INPUTS"
sudo -u litecloud test -x "$SOURCE"
sudo -u litecloud test -r "$SOURCE/.ncdata" || sudo -u litecloud test -r "$SOURCE/.ocdata"
sudo test ! -e "$DESTINATION" && sudo test ! -L "$DESTINATION"
sudo df -h "$(dirname "$DESTINATION")"
```

Stop if a source, marker or destination check fails. The destination must be
absent and outside the source, with an existing parent writable by the service
account. The package creates `/var/lib/litecloud` during installation. Allow
space for the file contents, SQLite and room for the running instance.
`sudo litecloud-admin` reads `/etc/litecloud/litecloud.env` and runs as
`litecloud`, so the simulation will also catch missing permissions deeper in the
tree.

### Compare the inventory, simulate, then copy

```sh
sudo litecloud-admin migration inspect "$SOURCE" "$INPUTS/mapping.json" --json
sudo litecloud-admin migration import \
  "$SOURCE" "$INPUTS/mapping.json" "$INPUTS/users.jsonl" "$DESTINATION" \
  --dry-run --json
```

Compare the account names, file counts and byte totals to the preparation
report. The simulation checks names, metadata, quotas, hash coverage and
destination conditions. It creates no directory, reads no file content and
reserves no space. Resolve any unexpected difference before removing
`--dry-run`.

```sh
sudo litecloud-admin migration import \
  "$SOURCE" "$INPUTS/mapping.json" "$INPUTS/users.jsonl" "$DESTINATION" --json
```

The copy streams data with a 64 KiB buffer, preserves modification times and
builds the index in a SQLite transaction. It leaves Nextcloud's files in place.
An ordinary failure cleans only the new destination it created. An abrupt
interruption may leave `.migration-pending` in a partial destination. Keep the
source and backup, investigate, and retry into a new destination.

On an unpackaged installation, run the same commands with `litecloud-server` as
the intended service account. In a development checkout the prefix is
`npm run cargo -- run --locked -p litecloud-server --`.

### Activate and validate accounts

1. Check `LITECLOUD_DATA_DIR` and the HTTPS origin in
   `/etc/litecloud/litecloud.env`. Keep the new address private or restricted
   until accounts and second factors are ready.
2. Run `sudo litecloud-admin users list` while the service is stopped. Compare
   the accounts with the migration report. Imported accounts start disabled.
   Enable the first reviewed account with
   `sudo litecloud-admin users enable alice`. To set a fresh password and enable
   it in one command, use `sudo litecloud-admin users password alice`. The file
   index is already built.
3. Start LiteCloud with `sudo systemctl start litecloud`. Sign in as the
   reviewed account and open representative files, including large files and
   names with accents or spaces. Check its quota and download sample files.
   Enroll
   [LiteCloud two-factor authentication](administration.md#enable-or-disable-2fa)
   where needed before making the endpoint public. Nextcloud's second factors
   and login restrictions require separate setup on LiteCloud.
4. Authorize a desktop or mobile client using a disposable sync directory and
   run the [client checklist](nextcloud-compatibility.md#client-validation).
   Reauthorize devices with LiteCloud app passwords. Once verified, enable the
   remaining reviewed accounts and create a [LiteCloud backup](backups.md).
   Review retention of the private password export and staging files.

## Cutover and rollback

Keep the original Nextcloud data and database frozen after cutover. Before
production writes begin, you can return traffic to that original installation.
After LiteCloud receives changes, preserve its current files and review the
creations, changes and deletions before reopening Nextcloud. Plan how to
reconcile them independently of the old Nextcloud index. `files:scan` refreshes
the Nextcloud file cache after changes on disk. Test client sync behavior again
before reconnecting existing sync folders.
[Nextcloud file commands](https://docs.nextcloud.com/server/stable/admin_manual/occ_files.html#files-scan).

To return to a snap whose services were all enabled, stop LiteCloud while
keeping client access blocked. Once the Nextcloud files are ready, restart the
snap and disable maintenance mode. Run `files:scan alice` before testing only if
you changed that account’s files on disk during rollback. For a snap with custom
service settings, restore the setup from before cutover.

```sh
sudo systemctl stop litecloud
sudo snap start --enable nextcloud
sudo nextcloud.occ maintenance:mode --off
sudo nextcloud.occ status
```

## Scope and limits

The import covers ordinary local files. Nextcloud file IDs, public links,
favorites, external storage, team folders, trash, versions, calendars and
contacts are outside its scope. Sessions, app passwords and MFA enrollment must
be established on LiteCloud.

Limits include 2,000 objects per directory, 100,000 per account, 32 path levels
and 1,024 bytes per path. Invalid names, symlinks, special files, unreadable
metadata and timestamps before 1970 stop the import. Linux accepts printable
names that Windows may reject on sync. WebDAV clients must encode backslashes as
`%5C`, and absolute paths, dot components and control characters are refused on
all hosts.

A `files_encryption` marker at the root or in any selected account stops the
operation. For encrypted files, obtain a decrypted export and verify its
contents separately. Check end-to-end encryption and moved keys as well. The
importer copies bytes and cannot verify that they are plaintext.
[Nextcloud encryption guide](https://docs.nextcloud.com/server/stable/admin_manual/configuration_files/encryption_configuration.html).
