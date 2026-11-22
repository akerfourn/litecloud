# LiteCloud

[Français](README.fr.md)

LiteCloud is a self-hosted file server for small installations. It targets
around ten users on a Linux server with 1 GiB of RAM. One Rust process serves a
static Preact/TypeScript web interface, stores metadata in SQLite, and keeps
user files as ordinary files on disk.

**Status: early, functional, and still being validated in real deployments.**
Automated tests cover the core file operations and protocol flows. Memory use on
the target hardware and interoperability with actual Nextcloud desktop and
mobile clients still need validation.

## Features

- Browse, search, upload, download, move, and copy files and folders in the web
  interface. Large browser uploads use
  [resumable chunks](docs/architecture.md#browser-uploads), with bounded retries
  while the page is open.
- Restore or permanently delete items in the trash, including previous copies of
  replaced files. See [folder sizes](docs/folder-sizes.md) and
  [storage usage](docs/storage-usage.md) for how sizes and quotas are reported.
- Preview images, text, code, and PDFs, or play audio and video on demand.
  [Preview limits and supported formats](docs/previews.md).
- Create [read-only public file links](docs/public-shares.md) with an optional
  password and validity period. Manage links on the web or through the supported
  subset of the Nextcloud OCS Share API.
- Manage local accounts, per-user quotas, independent app passwords,
  [two-factor authentication](docs/administration.md), and
  [invitation and recovery links](docs/account-links.md).
- Use WebDAV and Nextcloud Login Flow v2 with app passwords. See the
  [compatibility guide](docs/nextcloud-compatibility.md) for supported
  operations and the client validation checklist.
- Make and verify [offline backups](docs/backups.md), rebuild the file index
  from disk, or [migrate local Nextcloud files](docs/migration.md). Linux also
  supports [migration without a second copy](docs/migration-without-copy.md) on
  the same filesystem.

## Language

Use the header language selector to switch between English and French. When
signed in, the choice is saved to your account and follows you between browsers.
Select **Instance default** to inherit the server's setting. Before sign-in, the
selector saves the choice on that browser.

Administrators can set the default in
[Administration](docs/administration.md#change-the-instance-language). A new
instance defaults to English. For CLI messages, use an option such as
`litecloud-server --lang fr users list`.

## Run locally

Install Rust stable with rustfmt and Clippy, Node 24.15 or later in the 24.x
series, and npm 11.x. On Windows, use the
[development guide](docs/development.md) to set up the MSVC toolchain.

From the repository root, create a local account before starting the server:

```sh
npm ci
npm run user:add -- alice
npm run build
npm run preview
```

Enter a password of at least eight characters when prompted. LiteCloud creates
accounts only when requested. The initial quota is 10 GiB. To set it when
creating an account, use `npm run user:add -- alice --quota-gib 20`.

Open <http://127.0.0.1:8080> and sign in. The local instance uses `data/`, which
Git ignores. Press Ctrl+C to stop it before running offline commands.

For development, run `npm run dev:server` and `npm run dev` in separate
terminals, then open <http://127.0.0.1:5173>. Vite proxies API and Nextcloud
routes to the backend on port 8080. Restart the backend after Rust changes.

## Deploy and administer

Follow the [Linux deployment guide](docs/deployment.md) to build and install the
Debian package, configure HTTPS, and start the systemd service. The HTTP server
listens on loopback. For remote access, configure a reverse proxy and set
`LITECLOUD_PUBLIC_URL` to its exact HTTPS origin.

[Offline administrative commands](docs/administration.md) take the instance lock
and require the server to be stopped. On a packaged instance, use
`sudo litecloud-admin` to load its configuration and run as the service account.
See the [architecture guide](docs/architecture.md#backup-and-recovery) for
identity export and index recovery, and the [backup guide](docs/backups.md) for
a full restore.

| Variable                     | Purpose                                         |
| ---------------------------- | ----------------------------------------------- |
| `LITECLOUD_DATA_DIR`         | Private storage, defaults to `data`             |
| `LITECLOUD_LISTEN`           | HTTP bind, defaults to `127.0.0.1:8080`         |
| `LITECLOUD_WEB_DIR`          | Directory containing the built web interface    |
| `LITECLOUD_PUBLIC_URL`       | Exact origin used by browsers and clients       |
| `LITECLOUD_MAX_UPLOAD_BYTES` | File size limit, defaults to `1073741824`       |
| `RUST_LOG`                   | Log filter, defaults to `litecloud_server=info` |

Relative paths resolve from the working directory. Configure environment
variables explicitly. The web and data directories must be separate and cannot
contain each other. Without an explicit public URL, the origin is
`http://127.0.0.1:5173` in Vite development mode, or the listen address when the
backend serves the web interface. The Debian package uses port 8081 and reads
`/etc/litecloud/litecloud.env`.

## Design and limits

[Architecture and security](docs/architecture.md) explains the single-process
design, the storage model, and the resource limits. The web and WebDAV use the
same core file operations and account isolation.

LiteCloud focuses on personal file storage. CalDAV, CardDAV, federation,
external identity providers, server-side thumbnails, and application-level file
encryption are outside the supported scope. WebDAV listings are limited to 2,000
entries and XML responses to 4 MiB. The path depth limit is 32. Uploads in
progress and the trash count toward quota. A chunked upload needs room for both
the chunks and the assembled file.

## Development

Run `npm run check` and `npm run build`. See the
[development guide](docs/development.md) for platform setup, individual checks,
and the optional browser check. GitHub Actions runs Rust checks on Linux and
Windows, frontend checks on Linux, and builds Linux artifacts.

## License

LiteCloud is distributed under the [MIT License](LICENSE). Bundled third-party
components retain their own licenses and notices.
