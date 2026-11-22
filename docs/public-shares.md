# Public file links

[Français](fr/public-shares.md)

Create a read-only link to give someone access to an individual file without an
account. Each file can have multiple independent links. The supported scope is
public file reads. Folders, write-only drops and account-to-account sharing are
outside that scope.

## Create and manage a link

Open sharing from a file's action menu and create a link. The password and the
two dates are optional. The recipient can download the file or use the usual
[preview readers](previews.md), subject to the same thresholds and on-demand
media playback.

Files with active or scheduled links show a badge in both views. Open the badge
to manage the file's links. The shares page lists all links for the account,
including expired ones, and lets you copy, edit or revoke them. The list updates
after edits or an explicit refresh.

## Password and validity period

Share passwords have a minimum of eight characters and a maximum of 1,024 bytes.
When editing, leaving the protected link's password field blank keeps it.
Turning protection off removes it. The owner cannot retrieve the password from
the server. Send it separately from the URL.

The start and end are independent. An omitted start gives immediate access and
an omitted end means no expiry. The start is inclusive and the end exclusive. If
both are set, the end must follow the start.

The dialog shows the browser timezone. SQLite stores UTC seconds and
authorization uses the server clock. Dates previously set via API retain their
second precision if the field is untouched. Expiry is checked on access.

## Access and revocation

The reusable URL uses `/s#token=…` with a random 256-bit secret. The fragment
stays in the address for reuse and is absent from HTTP URLs. A same-origin POST
sends the secret in its body. Keep request bodies, cookies, and authorization
headers out of proxy logs.

Password-protected links withhold file metadata until unlocked. Passwords use
Argon2id and share the sign-in password calculation budget of one operation at a
time. Link opening has a separate instance budget of 30 requests per minute.
Five incorrect passwords lock the link for one minute, with the counter stored
in SQLite.

Unlock grants a separate, path-scoped HttpOnly and SameSite=Strict cookie for
one hour, also marked Secure on HTTPS. Reopening may prompt for the password.
Every HEAD and Range request rechecks the link, active owner, validity and
required grant. Public streaming has four slots out of eight total download
slots. An accepted stream retains its slot until it ends.

Changing a password or date invalidates temporary grants and preserves the link.
Revocation stops new requests and allows already accepted streams to finish. It
cannot remove downloaded copies.

Links follow files renamed or moved by LiteCloud. Copies have their own
identity. Sending a file to trash revokes its links permanently, including after
restoration. Changing or resetting the owner's password, modifying 2FA,
disabling the account or revoking all access also revokes public links.

SQLite stores a SHA-256 digest and an authenticated encrypted copy of the secret
so the owner can copy the link again. Encryption binds it to the owner and
digest in a context separate from TOTP. Keep `.mfa-key` with SQLite even when no
account uses 2FA. Restoring a backup revokes all public links and grants. Limits
are 1,000 links per user, 32 temporary grants per link and 2,048 grants per
instance. Expired grants are cleaned on opening.

## API

Share writes revalidate the authenticated session or app password within the
transaction. Source links are suspended during a file move and restored only
when indexing completes. Deletion and replacing a destination by copy or move
revoke the affected links before the filesystem change. An upload replacing an
existing file's content preserves its links. Reopen previews after a version
change. If a link remains suspended after an interrupted operation, revoke it
and create a new one for the intended file.

The native API supports `GET` and `POST /api/v1/shares`, and `PUT` and
`DELETE /api/v1/shares/{id}`. The list accepts a `path` filter. A PUT replaces
both time bounds. Omitted or null bounds remove the respective limit. Omit the
password to keep it or send an empty string to remove it.

Authenticated DAV exposes active and scheduled links through `oc:share-types`
and `oc:permissions`. OCS share operations use
`/ocs/v2.php/apps/files_sharing/api/v1/shares` with the same ownership checks.
Use `shareType=3` and `permissions=1`, an app password, and
`OCS-APIRequest: true`. The API accepts forms and JSON. Recipient lists are
empty. Password fields use `redacted` to indicate protection.

OCS `expireDate` accepts a UTC calendar date (`YYYY-MM-DD` at midnight) or an
RFC 3339 instant. The start time is configured in the web interface. The
returned URL includes the LiteCloud fragment. Nextcloud public WebDAV is outside
the compatibility scope. OCS flows still need testing with the actual client
apps.
[Nextcloud OCS Share API](https://docs.nextcloud.com/server/stable/developer_manual/client_apis/OCS/ocs-share-api.html).

SQLite schema 8 introduces shares and temporary grants indexed by file identity.
`time` validates calendar dates and RFC 3339 instants. See
[upgrade and rollback notes](administration.md#upgrade-an-existing-instance).
