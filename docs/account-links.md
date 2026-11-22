# Invitations and account recovery

[Français](fr/account-links.md)

Administrators create and revoke links after confirming with a fresh
[2FA code](administration.md#confirm-administrative-changes). Send links
privately to the intended recipient. LiteCloud requires no email service.

## Invite a user

1. Open Administration and start an invitation.
2. Enter a username and quota in GiB, then confirm with an authenticator code.
3. Copy the displayed link and send it privately.
4. The recipient opens the link, sets a new password, then signs in normally.

An invitation lasts seven days. Completing it creates an active account without
admin rights, with the username and quota chosen by the administrator. A new
invitation for the same username replaces the pending one. A username already
registered cannot be invited again.

## Reset a password

Use the lock action on the account row to generate a reset link. The link lasts
one hour and applies to active accounts. The password changes only after the
recipient completes the form. Users with 2FA must also provide an authenticator
code or an unused recovery code.

The reset retains the role and second factor and revokes web sessions, app
passwords, pending device approvals, and [public shares](public-shares.md). The
user then signs in again. A new reset link replaces the previous one.

## Manage pending links

The pending links list shows each recipient, link type and expiry. A fresh TOTP
code confirms revocation. Generate a new link if you close the initial copy
dialog. Used and expired links disappear from the list. Revoking the recipient's
or issuing admin's access invalidates their pending links. Restoring a backup
revokes all pending invitations and resets.

## Token handling

A link uses `/access#token=…`. The browser reads the fragment, removes it from
the address, and holds the token in page memory. The fragment is omitted from
navigation requests. Opening another link in the same tab replaces the previous
token. After reloading, reopen the original link.

The same-origin POST sends the token in JSON. Simply opening the URL, including
in a message preview, does not use the link. Responses use
`Cache-Control: no-store` and `Referrer-Policy: no-referrer`. SQLite stores the
SHA-256 digest of a 256-bit secret. Link consumption and the account change
share one transaction. The public endpoints are rate-limited and password
operations share the sign-in password calculation budget.
