# Migrate without a second local copy

[Français](fr/migration-without-copy.md)

On Linux, `migration move` renames the selected Nextcloud `<uid>/files`
directories into LiteCloud's `users/<id>/files` layout. It keeps the contents on
the same local filesystem and changes ownership for the service account. Allow
space for SQLite, the private recovery journal and normal operation.

Keep a verified, independent backup of the Nextcloud files, database and
configuration. The journal records the move and original permissions. Keep the
backup on separate storage so it can also cover a disk failure.
[Migration overview](migration.md).

## Rehearse before cutover

Install the [Debian package](deployment.md) and keep Nextcloud on its own
storage. To test LiteCloud, set
`LITECLOUD_DATA_DIR=/var/lib/litecloud/test-data` in
`/etc/litecloud/litecloud.env`. Create a disposable account with
`sudo litecloud-admin users add trial`, start the service and try a few uploads
and downloads through a separate address. Use a disposable sync directory for
any client test.

After testing, stop LiteCloud and point `LITECLOUD_DATA_DIR` at the intended
destination. Leave that path absent. The examples below use the default
`/var/lib/litecloud/data`. If your data lives on a different mount, follow the
[storage configuration guide](deployment.md#install-and-configure), including
systemd's write access, before picking the destination.

## Prepare the inputs

These examples assume the snap on the same Linux server as LiteCloud. Run them
in one shell and adjust the paths before using them. Obtain the exact data
directory while Nextcloud is running. Record the snap services' startup settings
so you can restore them if you return to Nextcloud.

```sh
NEXTCLOUD_DATA=$(sudo nextcloud.occ config:system:get datadirectory)
DESTINATION=/var/lib/litecloud/data
JOURNAL=/var/lib/litecloud-migrations/cutover-01
PREPARATION=/root/litecloud-preparation-test

sudo snap services nextcloud
sudo findmnt -o TARGET,SOURCE,FSTYPE --target "$NEXTCLOUD_DATA"
sudo findmnt -o TARGET,SOURCE,FSTYPE --target "$(dirname "$DESTINATION")"
sudo df -h "$(dirname "$DESTINATION")" "$(dirname "$JOURNAL")"
```

Compare the mounts for the source and the destination's parent. They must allow
renames between them. Matching disk names alone are insufficient if the paths
use different mounts. The journal needs a private, existing parent outside both
data directories. The Debian package creates `/var/lib/litecloud-migrations` for
root. Leave both the destination and journal directories absent. The LiteCloud
service account should have no write access to the journal.

While Nextcloud runs, generate the inputs and review the inventory. For other
installations, supply the mapping and password export yourself.
[Preparation files and report fields](migration.md#prepare-automatically-from-the-nextcloud-snap).

```sh
sudo litecloud-nextcloud-prepare "$PREPARATION" --fallback-quota-gib 1024
sudo python3 -m json.tool "$PREPARATION/report.json"

sudo /usr/bin/litecloud-server migration move \
  "$NEXTCLOUD_DATA" "$PREPARATION/mapping.json" "$PREPARATION/users.jsonl" \
  "$DESTINATION" "$JOURNAL" \
  --uid "$(id -u litecloud)" --gid "$(id -g litecloud)" --dry-run --json
```

Check the accounts, quota and size totals. The simulation checks the paths,
volume, permissions, and password export without moving anything or changing
ownership. Inspect any error before continuing. The move makes its final checks
offline, including the ability to rename without overwriting content. Use the
standalone binary with `sudo` for this path. `litecloud-admin` runs as the
service account and cannot use the root-owned exports or change owners on the
Nextcloud files.

## Move offline

### Freeze Nextcloud and regenerate the exports

Pause sync clients and block access to Nextcloud for the maintenance window.
Stop external jobs that can write files. Prevent a snap refresh during the move
using the host's update policy. Snap supports a temporary, per-snap hold where
available.
[Snap update controls](https://snapcraft.io/docs/how-to-guides/manage-snaps/manage-updates/).

Enable maintenance mode and run the preparation into a **new directory** while
the database still runs. Review the new report, then stop all Nextcloud snap
services and LiteCloud. Run a final `nextcloud.export` before this sequence with
client access already blocked, or take an offline snapshot after the services
stop. Verify the backup before moving files.
[Snap service controls](https://snapcraft.io/docs/how-to-guides/manage-snaps/control-services/).

```sh
sudo nextcloud.occ maintenance:mode --on
PREPARATION=/root/litecloud-preparation-final
sudo litecloud-nextcloud-prepare "$PREPARATION" --fallback-quota-gib 1024
sudo python3 -m json.tool "$PREPARATION/report.json"
sudo snap stop --disable nextcloud
sudo snap services nextcloud
sudo systemctl stop litecloud
```

Verify that every Nextcloud service is inactive and that LiteCloud has stopped.
Check `LITECLOUD_DATA_DIR` and the exact HTTPS origin in
`/etc/litecloud/litecloud.env`. Make sure only the two data directory parents
and the journal parent exist as intended. The destination and journal must still
be absent.

### Repeat the simulation and perform the move

```sh
sudo test ! -e "$DESTINATION" && sudo test ! -L "$DESTINATION"
sudo test ! -e "$JOURNAL" && sudo test ! -L "$JOURNAL"

sudo /usr/bin/litecloud-server migration move \
  "$NEXTCLOUD_DATA" "$PREPARATION/mapping.json" "$PREPARATION/users.jsonl" \
  "$DESTINATION" "$JOURNAL" \
  --uid "$(id -u litecloud)" --gid "$(id -g litecloud)" --dry-run --json
```

Proceed after the final simulation succeeds and its account and byte counts
match the intended scope. Run the same command with `--dry-run` removed:

```sh
sudo nice -n 10 ionice -c 2 -n 7 /usr/bin/litecloud-server migration move \
  "$NEXTCLOUD_DATA" "$PREPARATION/mapping.json" "$PREPARATION/users.jsonl" \
  "$DESTINATION" "$JOURNAL" \
  --uid "$(id -u litecloud)" --gid "$(id -g litecloud)" --json
```

Check for `"operation": "move-complete"` in the result before starting
LiteCloud. The tool builds the index and writes the journal before the first
rename. It uses `RENAME_NOREPLACE` and syncs the parent directories. Individual
account moves are atomic. File inodes and modification times are preserved. The
tool assigns the LiteCloud service owner, mode 0600 to files and 0700 to
directories. The journal records the original owners and modes. This metadata
work can take time on a slow disk.

### Verify before reopening client access

Use the
[account activation and validation steps](migration.md#activate-and-validate-accounts).
The move has already built the index, and accounts start disabled. Enable a
reviewed account and test sign-in, file downloads, and a disposable sync
directory before reconnecting existing desktop or mobile clients. Recreate MFA
and app passwords on LiteCloud as needed. Keep Nextcloud stopped and disabled
throughout the validation.

## Resume an interrupted move

After a failed rename or ownership change, keep both services stopped. Preserve
the destination and journal. The `.migration-pending` marker blocks startup
while LiteCloud's data is incomplete.

```sh
sudo /usr/bin/litecloud-server migration resume "$JOURNAL" --json
```

Use the original journal path and check for `move-complete` before enabling
accounts or starting LiteCloud. The journal identifies each directory on disk
and locates an account even if the process stopped just after renaming it. A
replaced path, different filesystem, changed source or an exposed journal stops
resumption. Keep the original mounts and permissions while diagnosing the error.

`.litecloud-move.json` in the Nextcloud data directory identifies the journal
and prevents a second import during the transition. Keep it in place. A restored
backup has different filesystem identities and requires its own recovery
procedure.

## Return to Nextcloud

Rollback returns the **current files** to the stopped Nextcloud instance. It
carries across LiteCloud-side additions, changes and deletions. Keep both
services off and sync clients disconnected while it runs.

```sh
sudo systemctl stop litecloud
sudo /usr/bin/litecloud-server migration rollback "$JOURNAL" --json
```

Check for `"operation": "move-returned"` before starting Nextcloud. The command
restores the original owner and permissions of recognized files. New items use
the original directory's owner and group and private 0600/0700 modes.
LiteCloud's trash and metadata remain in its own storage. If rollback is
interrupted, run `migration rollback` again with the same journal. LiteCloud's
startup stays blocked once the files have been returned.

Keep traffic blocked at the proxy and close any direct access to Nextcloud.
Restore the snap services to their previous settings. For a standard
installation with all services previously enabled, then for the example account
`alice`:

```sh
sudo snap start --enable nextcloud
sudo nextcloud.occ maintenance:mode --off
sudo nextcloud.occ files:scan alice
sudo nextcloud.occ status
```

If your setup had individual services disabled, restore only the services you
recorded. Scan each returned account by its original Nextcloud UID. Exit
maintenance mode before scanning and keep client traffic blocked until you have
checked the scan and opened representative files. Reopening Nextcloud may lead
to client resynchronization. Nextcloud uses its own account passwords, tokens
and metadata.
[Nextcloud file scan](https://docs.nextcloud.com/server/stable/admin_manual/occ_files.html#files-scan).

Keep the journal and source marker. For a later migration, confirm that the
rollback completed, archive the old source marker and choose a fresh destination
and journal. Leave the returned LiteCloud storage blocked.

## Filesystem and journal limits

The move supports ext2/ext3/ext4, XFS, Btrfs and tmpfs on Linux. The source and
destination must allow renames on the same local mount. The checks reject
network and overlay filesystems, symlinks, hard links, special modes, file
capabilities and detected Nextcloud encryption.
[File import limits](migration.md#scope-and-limits).

LiteCloud's `backup create` snapshots the instance data. Back up the external
journal separately and keep it private with the binary version used. Restoring
owners through the journal requires the original filesystem identities. Removing
the Debian package leaves data and journals available for recovery.
