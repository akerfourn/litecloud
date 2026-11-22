# Migrate without a second local copy

[Français](fr/migration-without-copy.md)

On Linux, `migration move` renames selected `<uid>/files` directories into
`users/<id>/files` on the same filesystem. Plan space for the new index,
identities and migration journal. The file contents remain on the same volume
throughout the move.

Verify an independent backup of the Nextcloud files, database and configuration
first. Finish the final backup or sync after stopping writes. The journal tracks
metadata and filesystem identities. Keep the backup independent of the migration
disk.

## Rehearse before cutover

Try the web app and clients with disposable files and a separate domain. For
example, set `LITECLOUD_DATA_DIR=/var/lib/litecloud/test-data` and create a
trial account with `sudo litecloud-admin users add trial`. Keep Nextcloud on its
own storage. Stop the trial service and restore the final data path in its
configuration before cutover. Leave the final destination
`/var/lib/litecloud/data` nonexistent.

## Prepare the inputs

For the snap,
[prepare the mapping and inventory](migration.md#prepare-automatically-from-the-nextcloud-snap):

```sh
sudo litecloud-nextcloud-prepare /root/litecloud-preparation \
  --fallback-quota-gib 1024
```

Review `report.json` and the dry-run command printed by the helper. For other
installations, prepare `mapping.json` and private `users.jsonl` using the
[same formats and hash checks as import](migration.md). Imported accounts start
inactive.

The package creates `/var/lib/litecloud` for the service and
`/var/lib/litecloud-migrations` for root. Choose a fresh journal directory
outside the served storage. It records paths, filesystem identities, original
owners and permissions. The service account must not be able to modify it. For
the snap's ownership layout, use the standalone binary as root for move, resume
and rollback.

Example dry run, with paths to adapt:

```sh
sudo /usr/bin/litecloud-server migration move \
  /var/snap/nextcloud/common/nextcloud/data \
  /migration/mapping.json /migration/users.jsonl \
  /var/lib/litecloud/data \
  /var/lib/litecloud-migrations/cutover-01 \
  --uid "$(id -u litecloud)" --gid "$(id -g litecloud)" --dry-run
```

The dry run checks accounts, quotas, paths, filesystems and supported
permissions without creating directories or changing ownership. The actual
operation repeats preparation offline and checks the filesystem supports renames
without overwriting an existing destination.

## Move offline

Disconnect clients. For the snap, enable maintenance and disable all snap
services, including cron and Redis. Prevent automatic refresh during cutover.
Stop LiteCloud and verify the final backup while both services are stopped.

```sh
sudo nextcloud.occ maintenance:mode --on
sudo snap stop --disable nextcloud
sudo systemctl stop litecloud
```

Run with both the destination and journal paths still nonexistent:

```sh
sudo nice -n 10 ionice -c 2 -n 7 /usr/bin/litecloud-server migration move \
  /var/snap/nextcloud/common/nextcloud/data \
  /migration/mapping.json /migration/users.jsonl \
  /var/lib/litecloud/data \
  /var/lib/litecloud-migrations/cutover-01 \
  --uid "$(id -u litecloud)" --gid "$(id -g litecloud)"
```

The tool prepares the index and journal first. Each directory is renamed
atomically with `RENAME_NOREPLACE` and both parents are synced. Atomicity
applies per account. A failed rename stops the move. Files retain inodes and
modification times. Ownership changes to the LiteCloud service account, mode
0600 for files and 0700 for directories. Original UIDs, GIDs and modes are
journaled. Metadata work can take time on a slow disk.

Verify account access before enabling it:

```sh
sudo litecloud-admin users list
sudo litecloud-admin users enable alice
sudo systemctl start litecloud
```

The index is already populated. Leave Nextcloud stopped and disabled. Keep its
storage separate from the files now managed by LiteCloud.

## Resume an interrupted move

If a rename or permission change fails, already moved data is retained.
`.migration-pending` prevents a partial LiteCloud instance from serving. Keep
both services stopped and preserve the destination, marker and journal.

```sh
sudo /usr/bin/litecloud-server migration resume \
  /var/lib/litecloud-migrations/cutover-01
```

The journal uses filesystem identities to locate each account even if the
process stopped immediately after a rename. A replaced path, different volume,
changed content or insufficient journal privacy stops resumption. Keep the
journal at its original path and avoid editing it.

`.litecloud-move.json` in the Nextcloud root identifies the responsible journal
and blocks a second import of that source. A restored copy has different
filesystem identities and requires its own recovery procedure.

## Return to Nextcloud

Rollback returns the **current files**, including LiteCloud-side creations,
modifications and deletions. Keep both services stopped and clients
disconnected:

```sh
sudo systemctl stop litecloud
sudo /usr/bin/litecloud-server migration rollback \
  /var/lib/litecloud-migrations/cutover-01
```

Rollback restores the original owners and modes for entries it recognizes. New
items use the original Nextcloud directory's owner and group and private
0600/0700 permissions. LiteCloud's trash and native metadata stay with its
storage. An interrupted rollback can be resumed by running `rollback` again.
`migration resume` refuses a forward move once rollback has started.

LiteCloud remains blocked after the files have been returned. Keep client access
blocked at the proxy while bringing Nextcloud back up and rescanning with
`files:scan`. Check the result before reopening access. File identities may
change and cause resynchronization. Nextcloud uses its existing accounts,
passwords, tokens and metadata.
[Nextcloud file commands](https://docs.nextcloud.com/server/stable/admin_manual/occ_files.html).

Keep both the journal and the source marker for reference. For a subsequent
migration, verify the rollback completed, archive the old source marker, and use
a new LiteCloud destination.

## Filesystem and journal limits

Use the same local mount for source and destination. Supported Linux filesystems
are ext2/ext3/ext4, XFS, Btrfs and tmpfs. Network and overlay filesystems,
symlinks, hard links, special modes, file capabilities, and detected Nextcloud
encryption are refused. The
[ordinary import limits](migration.md#scope-and-limits) also apply.

The external journal is outside the snapshot made by `backup create`. Keep it
private and back it up separately with the binary version used. Original
ownership recovery depends on that journal and the original filesystem
identities. Removing the package leaves the files and journal in place.
