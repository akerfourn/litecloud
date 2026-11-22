# Nextcloud compatibility

[Français](fr/nextcloud-compatibility.md)

LiteCloud implements the subset of Nextcloud interfaces needed for everyday file
operations. The web interface uses the native API and shares its file operations
and access checks with WebDAV. Local HTTP tests cover the protocol. Validation
with real desktop and mobile apps remains open.

## Supported operations

| Interface     | Support                                                             |
| ------------- | ------------------------------------------------------------------- |
| `/status.php` | Discovery, installed server state and LiteCloud identity            |
| OCS v1/v2     | Capabilities, current user and revocation of the current app token  |
| Login Flow v2 | Start, browser sign-in and approval, single-use token delivery      |
| Basic Auth    | Revocable app password                                              |
| WebDAV        | `/remote.php/dav/files/{user}/` and `/remote.php/webdav`            |
| Reads         | `OPTIONS`, `PROPFIND` with depth 0/1, `GET`, `HEAD`, single Range   |
| Writes        | `PUT`, `MKCOL`, `MOVE`, `COPY`, and `DELETE` to LiteCloud trash     |
| Conditions    | `If-Match`, `If-None-Match`, `Overwrite`, same-origin `Destination` |
| Metadata      | Stable IDs, permissions, dates, type, size and quota                |
| Large uploads | Chunking v2, listing, resumption, deletion and assembly             |
| OCS Share API | Read-only public file links, creation, listing, edits, revocation   |

The Nextcloud version fields advertise a **32.0 compatibility profile**.
LiteCloud identifies itself by name and exposes its own version through
`/api/v1/server`. Capabilities indicate the supported features. See
[public shares](public-shares.md#api) for the OCS v2 sharing subset.

## Login and transfers

Set the public URL to an exact HTTPS origin without a subpath. Login Flow and
WebDAV destination checks use the configured origin. Web sign-in grants the
client its own app password after explicit approval. Basic Auth takes this app
password. The approval page reads a browser identifier from the URL fragment and
removes the fragment.

The polling endpoint accepts POST with `token` in a URL-encoded form, or a query
token with an empty body for clients such as the iOS SDK. Duplicate or
conflicting parameters are refused. Polling returns the app password once after
approval. Keep bodies, query parameters, and responses out of logs.

Android 35.0.2 checks the OCS user record and sends HEAD to the user's DAV root.
A valid collection returns 200 with metadata and no content. The HTTP suite
covers this request sequence with authentication and account isolation. Use the
`nextcloud_login_poll` event to check for the status returned during polling
(404 while pending, 200 on delivery); it omits credentials and account details.

```sh
sudo journalctl -u litecloud --since '5 minutes ago' --no-pager \
  | grep nextcloud_login_poll
```

Uploads allow up to 10,000 numbered chunks. The server lists them for resumption
and sorts them at assembly without serving their contents individually. Assembly
verifies `OC-Total-Length` and supports `X-OC-Mtime` to preserve the file
modification time. File limits and quota still apply. Allow room for both chunks
and the assembled file.

## Unsupported operations

- Login Flow v1, LDAP/OIDC, CalDAV, CardDAV, Nextcloud apps, Talk and
  federation.
- Nextcloud public WebDAV, folder and account-to-account sharing, server
  thumbnails, favorites, versions, trash APIs, and Nextcloud file encryption.
  Files deleted via WebDAV go to the LiteCloud web trash.
- DAV property changes, `LOCK`, `UNLOCK`, `REPORT`, `Depth: infinity`, and
  multipart Range. `PROPPATCH` returns a refusal in a multistatus response.
  Unknown `PROPFIND` properties receive individual 404 entries.

Responses reject operations that exceed the 2,000-entry or 4 MiB XML limits. The
maximum path depth is 32.

## Migrating data

[Offline import](migration.md) copies selected local files, quotas and
compatible password hashes into a new LiteCloud data directory. File IDs,
sessions, app tokens, shares, versions, trash, external storage, and MFA from
Nextcloud are outside the import scope. Authorize clients again. Both servers
require exclusive write access to their own storage.

## Client validation

Use a disposable account and sync folder first. On the desktop and mobile
versions you intend to use, add the HTTPS URL and approve the device in the
browser. Verify directory listing, simple and chunked upload, download, copy,
rename, move, deletion, interruption and resumption, modification conflicts, and
device revocation. Clients can propagate deletions. Verify their initial sync
behavior before connecting a directory containing your only copy.

## References

- [WebDAV operations](https://docs.nextcloud.com/server/latest/developer_manual/client_apis/WebDAV/basic.html)
- [Login Flow v2](https://docs.nextcloud.com/server/latest/developer_manual/client_apis/LoginFlow/index.html#login-flow-v2)
- [Chunked upload](https://docs.nextcloud.com/server/latest/developer_manual/client_apis/WebDAV/chunking.html)
- [OCS API](https://docs.nextcloud.com/server/latest/developer_manual/client_apis/OCS/ocs-api-overview.html)
