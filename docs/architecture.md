# Architecture and security

[Français](fr/architecture.md)

## Design goals

LiteCloud targets personal storage for around ten accounts on a small Linux
server with 1 GiB of RAM. It uses one Rust process, SQLite, and ordinary files
on disk. The native web API and the Nextcloud-compatible interfaces share the
same file operations and account isolation.

```text
Preact web app   --> Native API  --+
                                  +--> files --> cap-std: file content
Nextcloud client --> WebDAV/OCS  --+         +--> SQLite: accounts and metadata
```

`auth` manages sessions and devices, `files` implements shared operations, and
`storage` confines filesystem access. The authenticated identity determines
which account can be accessed, including on routes that contain a username. The
frontend is static. It sorts, filters, searches and renders the current folder
in batches of 100. The theme, list/grid view and signed-out language choice are
stored in `localStorage`. SQLite stores the instance default and the optional
per-account language. Fonts, icons and preview assets are served locally.

## Storage and consistency

```text
data/
  litecloud.sqlite3       accounts, credentials, sessions, devices, index
  .mfa-key               private key for TOTP and public share secrets
  .instance.lock          exclusive instance lock
  users/<stable-id>/
    files/                user files
    trash/                archived objects and restore manifests
    temporary/            unpublished writes
    chunks/               staged WebDAV uploads
```

The random directory ID is independent of the username. File contents remain
readable without SQLite. The private data directory is separate from the web
root. SQLite uses versioned migrations, foreign keys, WAL, `synchronous=FULL`,
and parameterized queries. One mutex-protected connection runs off the HTTP
loop. Reading unchanged metadata leaves the index untouched.

Metadata reads share the mutation lock through the disk scan and index update. A
DAV directory and its children's properties come from one snapshot. Blocking
work retains its lock if the HTTP request is cancelled, and downloads release it
before sending file content.

Writes go to temporary files, check the byte count, sync to disk, and publish by
rename on the same filesystem. Copies are staged before publication.
Replacements and ordinary deletes archive content in the trash. Restore requires
a free destination. A failed operation cleans its staging area and retains any
manifest whose archived content was already published.

ETags are invalidated before writes so that an interrupted write cannot hide a
published change from clients. Parent directories are synced on Unix. Disk
writes and SQLite commits are separate, so recovery may require reindexing and a
client resync. A restart cleans unpublished temporary files. Staged WebDAV
chunks remain available until expiry and are cleaned when opening new uploads.

## Browser uploads

The browser queues files and sends one request at a time. Files smaller than 32
MiB use a direct PUT. Larger files use the existing WebDAV chunking API with 8
MiB slices, without loading the entire file into memory. The browser uses
`GET /api/v1/upload-limits` to check the complete file size and maximum chunk
count before uploading. The browser session and origin checks apply to both
paths.

A proxy HTTP 413 on a direct upload triggers chunking. A 413 on a chunk halves
its size down to 256 KiB, within the server limit of 10,000 chunks. Temporary
connection failures retry only the current chunk, at most twice, after one and
two seconds. Permission, quota, and conflict errors stop the upload.

Finalization assembles the file and uses `If-None-Match: *` to avoid replacing a
file that appeared during the upload. If the final response is lost or the user
cancels at that point, inspect the folder before trying again. Finalization can
complete before the browser receives confirmation.

Chunks and the assembled temporary file coexist during finalization and both
count toward quota. On failure or cancellation the browser tries to clean up the
chunks for up to five seconds. Otherwise the WebDAV expiry rules apply. Browser
resume state lasts only while the page remains open.

## Authentication and isolation

- An operator or an administrator with 2FA creates local accounts. Passwords
  have a minimum of eight characters and a maximum of 1,024 bytes.
- Native passwords use Argon2id with 19 MiB, two passes and parallelism of one.
  One password calculation runs at a time. The login budget is 30 requests per
  minute for the instance.
- Session and app tokens use 256 bits from the system random number generator.
  SQLite stores their SHA-256 digests. Session cookies are HttpOnly and
  SameSite=Lax with a fixed 24-hour lifetime. HTTPS adds Secure and the
  `__Host-` prefix. Duplicate session cookies and repeated Authorization headers
  are rejected.
- Browser writes require the exact origin and a custom header, including sign-in
  and device approvals. Role and second-factor checks for admin writes are
  enforced on the server. A fresh TOTP code is consumed in the same transaction
  as each administrative write. [Administration](administration.md).
- Login Flow v2 requests last 20 minutes. Explicit approval opens a five-minute,
  single-use window for collecting the app password. Each account can have up to
  20 independent, revocable app passwords. App password issuance and approval
  revalidate the session, expiry, account and second factor within the
  transaction. [Nextcloud compatibility](nextcloud-compatibility.md).
- Password changes revoke browser sessions, app passwords and public links. File
  writes recheck access before publication. Downloads already accepted can
  finish. [Public file links](public-shares.md).
- Relative paths are validated. Dot components, control characters, symlinks and
  special files are refused. Windows naming rules apply on Windows hosts. Unix
  preserves printable names that Windows may refuse, including `*`, `:` and `\`.
  WebDAV encodes path components and rejects raw backslashes. `cap-std` confines
  path resolution to the user's directory.
- Ordinary downloads use attachment disposition, a generic content type and
  `nosniff`. The web app uses a restrictive CSP and disallows framing.
  [Preview delivery and limits](previews.md).

LiteCloud assumes exclusive control of local storage, a dedicated service
account and a trusted operator. Keep the data directory private (`0700` on Unix,
restricted ACLs on Windows). Application files and backups are stored in
plaintext. The MFA key protects secrets when only the database is leaked. Keep
the key and database together in private backups.

## Resource limits

| Resource                        | Limit or default             |
| ------------------------------- | ---------------------------- |
| Blocking threads                | 4                            |
| Pending storage jobs and writes | 8 each                       |
| Active HTTP requests            | 16                           |
| Concurrent uploads / downloads  | 2 / 8                        |
| Concurrent public downloads     | 4 of the 8 download slots    |
| Concurrent PROPFIND responses   | 2                            |
| Incoming / outgoing XML         | 64 KiB / 4 MiB               |
| JSON and form bodies            | 16 KiB                       |
| Upload duration / idle time     | 1 hour / 30 seconds          |
| Default file limit              | 1 GiB                        |
| Listing / account inventory     | 2,000 / 100,000 entries      |
| Path depth / name / path length | 32 / 255 bytes / 1,024 bytes |

XML parsing rejects DTDs and bounds node and property counts. The storage
budgets remain held while work or cleanup continues, including after an HTTP
cancellation. Transfers count against quota along with files and trash. Writes
check real disk usage rather than using the display cache. Disk scans scale with
the number of entries. A reconstructible incremental accounting model is a
possible optimization once real measurements justify it.

The provisional Linux RSS targets are below 64 MiB idle and 128 MiB during two
transfers. Those targets require measurements on hardware and file trees
representative of the intended deployment. Measure OS page cache and reverse
proxy usage separately. Release builds target generic CPUs.

Authentication and public-link opening use instance-wide rate limits, which a
busy source can exhaust. A proxy can add per-source rate limiting.

## Backup and recovery

[Offline backup and restore](backups.md) copy and verify the instance with
bounded memory. Restore checks SQLite and revokes previously issued access.

`users export` writes a versioned identity manifest with account IDs, names and
quotas. `users import` associates those IDs with existing directories and
creates inactive accounts. `users password` assigns new access. Identity exports
omit credentials, roles and sessions. Keep a full snapshot to retain the
database, login identities and second factors.

`reindex alice` rebuilds the user's metadata from disk, including for an
inactive account. One transaction preserves IDs for existing paths, adds new
paths, deletes stale rows, and renews ETags even if sizes and timestamps match.
The walk is bounded and uses a temporary SQLite table. An invalid or unreadable
path aborts the whole transaction. `--dry-run` rolls back the transaction and
`--json` reports `dry_run`, `entries` (excluding the root), and `removed`.
Opening the instance still performs its normal initialization and temporary file
cleanup. Stop the service and check mounts before reindexing. Existing client
sync identities may be lost after partial recovery.

[Nextcloud import](migration.md) creates a new index and imports files and
compatible password hashes.
[Linux in-place migration](migration-without-copy.md) uses a protected external
journal and physical filesystem identities to track renames, resume an
interrupted move and return the current files to Nextcloud.

## Implementation choices

- `rusqlite` embeds SQLite in the process. `cap-std` confines filesystem access
  using directory handles. `same-file` recognizes aliases for the same object.
  Linux migration uses `rustix` for no-replace renames and permission updates.
- `argon2`, `bcrypt`, `getrandom`, `sha2` and `zeroize` implement password
  verification, system randomness and secret handling. Bcrypt is limited to
  compatible imported passwords. `totp-rs` implements TOTP, `qrcode` draws
  enrollment codes and `chacha20poly1305` protects TOTP and share secrets.
- `roxmltree` parses bounded WebDAV XML. `url`, `percent-encoding`, `base64`,
  `httpdate`, `mime_guess` and `time` handle protocol formats.
- `clap` and `rpassword` provide the offline CLI and hidden password entry.

See the
[OWASP password storage guidance](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html)
and the
[cap-std directory API](https://docs.rs/cap-std/latest/cap_std/fs/struct.Dir.html).
