# Account storage usage

[Français](fr/storage-usage.md)

The personal quota meter and the admin account list read persistent statistics
from SQLite. Opening either screen does not scan files.

## What the totals cover

`folder_sizes` tracks four areas per account: `files`, `trash`, `temporary` and
`chunks`. An empty path represents the root of an area. The files area uses the
[folder size cache](folder-sizes.md). The other areas are private to the server.

Once all four roots are ready, `user_storage_totals` stores one complete
measurement with separate file, trash and transfer counts. Transfers combine
temporaries and chunks. The quota meter distinguishes these categories in its
legend and accessible text. All categories count against quota and include the
logical byte sizes of archive and transfer metadata.

## Refresh and consistency

One background worker measures all areas for active and disabled accounts. It
reads only file metadata in bounded batches, prioritizing interactive
operations. Directory listings are capped at 2,000 entries for user folders and
100,000 for internal areas.

Writes invalidate the affected roots first. Archiving or restoring a folder can
reuse subtree measurements. Replaced or removed chunks invalidate their area,
and active uploads keep temporary sizes unstable until cleanup. An outdated or
partial calculation cannot become the current total. An error or symlink
postpones publication.

The last complete result survives updates and restarts and is shown with `≈`
while stale. A pending result without a complete measurement is unknown. Actual
writes still check real disk usage. OCS and WebDAV use the persistent total when
available, with a 30-second cached disk measurement during initial calculation.
Web reads use the persistent cache exclusively.

## API and web interface

`GET /api/v1/quota` returns the quota and usage fields `used`, `files`, `trash`,
`transfers`, and `size_status` (`ready`, `stale` or `pending`). Byte totals can
be `null` until the first complete measurement.

`GET /api/v1/admin/users` embeds the measurement in each account's `usage`.
`/api/v1/admin/users/{username}/usage` reads the same cache. Admin requests
require the role and a browser session verified with 2FA.

The admin list and personal meter refresh SQLite reads every two to ten seconds
while work is pending, pause on hidden pages and stop once ready. Manual refresh
reads the cache. A network error leaves previously loaded values available.

## Restart, reindex and backup

Startup cleanup invalidates the temporary area when needed. Full backups retain
both tables. Changes made directly on disk require an offline
[`reindex`](architecture.md#backup-and-recovery). The last complete value
remains available during a recalculation. A dry run leaves the cache unchanged.
When upgrading from version 0.7.x, LiteCloud keeps the measured folder sizes and
calculates trash and transfer usage in the background. See
[schema and rollback notes](administration.md#upgrade-an-existing-instance).
