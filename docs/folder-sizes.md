# Folder sizes

[Français](fr/folder-sizes.md)

LiteCloud calculates recursive folder sizes from file metadata and stores the
totals in SQLite. Displayed folder sizes cover ordinary files and subfolders.
Trash and transfer staging count toward
[per-account storage usage](storage-usage.md).

## Background calculation

A single cooperative worker reads metadata without loading file content. It
processes up to 16 entries per batch, yielding after about 10 ms of metadata
work. An individual filesystem call can take longer. It pauses for at least 100
ms between batches and backs off on slow disks. It checks for work every two
seconds when idle. Interactive storage operations have priority.

Memory is bounded by the current directory listing (up to 2,000 visible
entries), a small metadata batch and immediate descendants. The work queue and
totals persist in SQLite. This scheduling is internal to the server process and
needs no system scheduler settings.

## Consistency and restart

Writes mark affected directories stale before touching files. Updating a file
recalculates its immediate parent and rolls up already measured child totals. A
completed move reuses the subtree totals, while copy or restore discovers work
for the destination. A mutation invalidates older in-progress calculations.

Restart preserves completed totals and the pending queue. The interrupted
directory restarts from its first entry. Filesystem errors and symlinks leave
results stale or pending. The worker logs errors without usernames or filenames,
then retries after five minutes.

After editing files directly on disk, stop the server and run
[`reindex`](architecture.md#backup-and-recovery). A successful reindex
invalidates the user's size cache. A dry run leaves it intact. Full backups
include the cache. The
[upgrade notes](administration.md#upgrade-an-existing-instance) describe SQLite
compatibility.

## API and display

List and grid views show a calculation state until a complete total exists. A
value such as `≈ 1.2 GiB` is the last complete total during an update. A
completed empty folder displays zero.

`GET /api/v1/files` provides `size` and `size_status` (`ready`, `pending` or
`stale`). The browser refreshes pending folder sizes through the
session-authenticated `GET /api/v1/folder-sizes?path=…` endpoint. It reads
SQLite and also returns the updated ETag for use in file preconditions. Requests
are spaced two to ten seconds apart, pause on hidden pages, and stop when totals
are ready. Folder navigation cancels stale requests. On failure, use manual
refresh.

WebDAV exposes the recursive total in `oc:size`. Unknown totals use `-1`
(Nextcloud's `SPACE_NOT_COMPUTED`). A stale total remains available during
refresh. Publishing a changed total also updates the directory and parent ETags.
Collection `DAV:getcontentlength` and HEAD report zero content length.
[Nextcloud WebDAV](https://docs.nextcloud.com/server/stable/developer_manual/client_apis/WebDAV/basic.html).
