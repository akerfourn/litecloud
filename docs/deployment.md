# Linux deployment

[Français](fr/deployment.md)

LiteCloud runs on a dedicated system account behind a TLS reverse proxy. A
release includes the Rust binary, embedded SQLite, and the compiled web
interface. Build on a separate machine if the target server has limited RAM.

## Build the Debian package

On a development machine with Node and a running Linux Docker engine:

```sh
npm run package:deb
```

The script uses Docker directly or from the default WSL distribution on Windows.
It builds the frontend and Rust binary, runs the Linux backend tests, then
verifies package installation, upgrade, removal, and the HTTPS proxy in a
disposable Ubuntu 22.04 container. The package appears in `target/packages/` as
`litecloud_<version>_amd64.deb`. The build context selects the source files
needed for packaging and excludes local data and Git history.

The builder uses Debian 12 and the stable compiler from `rust:bookworm`. The
package needs glibc 2.34 or later and declares the detected shared library
dependencies through `dh_shlibdeps`. The amd64 package is the CI target. To
build for arm64, use `npm run package:deb -- linux/arm64` with a builder that
supports that architecture and verify it separately.

GitHub Actions builds the Debian package when a branch push changes the version
in `debian/changelog`. Use the same command locally to verify a package before
changing its version.

On the default branch, GitHub Actions publishes the verified amd64 package after
the CI checks pass. The release tag includes the full Debian version, for
example `debian/0.12.1-1`. Releases for application versions without a suffix
use the notes in `docs/releases/<debian-version>.md`. Versions with an `alpha`,
`beta`, `rc` or similar suffix get a generic testing message and the GitHub
pre-release label. To publish a version already on the default branch, run the
**ci** workflow manually from the **Actions** tab.

## Install and configure

Transfer the package to the server. Replace the example package name with your
built file.

```sh
sudo apt install ./litecloud_0.12.1-1_amd64.deb
sudoedit /etc/litecloud/litecloud.env
```

| Path                                    | Purpose                                   |
| --------------------------------------- | ----------------------------------------- |
| `/usr/bin/litecloud-server`             | Server and offline commands               |
| `/usr/sbin/litecloud-admin`             | CLI with the service account and settings |
| `/usr/sbin/litecloud-nextcloud-prepare` | Nextcloud snap migration preparation      |
| `/usr/share/litecloud/web/`             | Compiled web interface                    |
| `/etc/litecloud/litecloud.env`          | Root-owned configuration, mode 0600       |
| `/var/lib/litecloud/data/`              | Private storage, created on first use     |
| `/var/lib/litecloud-migrations/`        | Private root-owned migration journals     |

The installer creates the `litecloud` system user and the private
`/var/lib/litecloud` parent directory (mode 0700). Initial setup leaves the
application data directory available as a fresh migration destination. You
create the first application account and start the service explicitly.

Set the public URL to the exact HTTPS origin without a path:

```sh
LITECLOUD_DATA_DIR=/var/lib/litecloud/data
LITECLOUD_LISTEN=127.0.0.1:8081
LITECLOUD_MAX_UPLOAD_BYTES=1073741824
LITECLOUD_PUBLIC_URL=https://litecloud.example.com
LITECLOUD_WEB_DIR=/usr/share/litecloud/web
```

Use literal assignments compatible with both the shell and systemd
`EnvironmentFile`, with absolute paths and quotes around values that contain
spaces. Avoid `export`, commands and variable references. systemd and
`litecloud-admin` load this file explicitly. dpkg preserves it as a conffile.
The package uses port 8081 to leave port 8080 available to the Nextcloud snap.
Check that the port is free with `sudo ss -ltnp '( sport = :8081 )'` and review
any older local configuration that still uses 8080. Preview and Vite development
use backend port 8080.

For a fresh installation, create an account. If migrating from Nextcloud,
complete the [migration](migration.md) before creating an account here.

```sh
sudo litecloud-admin users add alice
```

Choose a password of at least eight characters. The default quota is 10 GiB and
`--quota-gib 20` sets a different quota. Configure TLS, then start:

```sh
sudo systemctl enable --now litecloud
sudo systemctl status litecloud
sudo journalctl -u litecloud -n 50
```

The service binds to loopback, uses `UMask=0077` and can write inside
`/var/lib/litecloud`. `MemoryMax=256M` limits the process and can cause a
restart if reached. Measure memory on the actual server. To use another volume,
mount it under `/var/lib/litecloud` or update `ReadWritePaths` with
`sudo systemctl edit litecloud` and run `sudo systemctl daemon-reload`. systemd
does not substitute the data directory variable in that setting. The data
directory must be a real directory rather than a symlink.

## Reverse proxy

Use the existing reverse proxy if it already owns ports 80 and 443. If the
Nextcloud snap is installed, check its port use before making changes. A
separate trial domain keeps existing sync clients pointed at Nextcloud.

Use `nginx-litecloud.conf` from `deploy/` in the checkout, the root of the CI
archive, or `/usr/share/litecloud/examples/` on a packaged system. Set the
hostname, certificates and listen addresses. If the host already has a TLS
virtual host for this origin, adapt its `location /` block. The package leaves
proxy configuration to the operator.

The example streams HTTP/1.1 to `127.0.0.1:8081`, disables full request and
response buffering, disables caching, and avoids automatic upstream retries.
Keep access logs free of secrets. nginx errors may include request URIs, so keep
error logs private and avoid debug logging.

```sh
sudo nginx -t
sudo systemctl reload nginx
```

The package check covers HTTPS, Secure cookies, streaming chunked uploads, range
downloads, and origin checks with this proxy. Verify DNS, certificates, routing,
and systemd service state on your own server.

For Caddy, adapt the `Caddyfile` from the same directory:

```caddyfile
litecloud.example.com {
    reverse_proxy 127.0.0.1:8081 {
        transport http {
            response_header_timeout 1h
        }
    }
}
```

Validate the config before reloading. Avoid caching private responses and
buffering whole uploads. The default file limit is 1 GiB and user quotas also
apply. The backend upload deadline is one hour, with an idle limit of 30 seconds
while receiving content.

## Administration and backups

Web administrators with 2FA can edit quotas while the service runs.
[Administration](administration.md). Stop the service for commands that take the
exclusive instance lock. The wrapper uses the same environment and system
account as the service.

```sh
sudo systemctl stop litecloud
sudo litecloud-admin users list
sudo litecloud-admin users password alice
sudo litecloud-admin users export --output /var/lib/litecloud/accounts.json
sudo systemctl start litecloud
```

Keep verified [full backups](backups.md) and a separate copy of the identity
manifest. If recovering from only the files and identity manifest, preserve the
damaged state before using `users import`, `reindex alice --dry-run`,
`reindex alice` and `users password alice` to rebuild an account.

## Clients and cutover checks

Test the HTTPS endpoint with disposable data. For generic WebDAV, use an app
password and `https://litecloud.example.com/remote.php/dav/files/alice/`. For
Nextcloud apps, add the HTTPS origin and authorize each device in the browser.
Check uploads, downloads, edits, moves, deletes and resuming downloads with the
client versions you use. For the first sync, choose a disposable local folder
rather than a folder already linked to Nextcloud.
[Client validation checklist](nextcloud-compatibility.md#client-validation).

## Upgrade and remove

`debian/changelog` sets the package version. The leading version matches the
Rust and npm application version. The suffix `-1` identifies the first packaging
revision for that application version. For example, package `0.12.1-1` contains
LiteCloud `0.12.1`. Later revisions can change the packaging without changing
the application version. The build checks that the application and package
versions agree.

1. Verify a backup and put the service back in the state you want after the
   upgrade. [Backups](backups.md).
2. Install the new package with
   `sudo apt install ./litecloud_<version>_amd64.deb`, using its actual
   filename.
3. Review dpkg's configuration prompts and check the service status, logs, and
   ordinary file operations.

The package restarts a running service after successful configuration. Stopped
services stay stopped, and boot enablement is retained. Local `policy-rc.d`
rules apply. With no active systemd manager, the package skips the restart. A
restart error reported by systemd fails package configuration. Keep the service
running before an upgrade if you want it restarted for you.

SQLite migrations run when the server opens the database. See the
[schema and rollback notes](administration.md#upgrade-an-existing-instance)
before upgrading. Preserve the database with its `.mfa-key` and keep the
corresponding files as part of a verified backup.

`sudo apt remove litecloud` preserves configuration. `sudo apt purge litecloud`
removes the packaged conffiles. Both preserve the service account and data.

## Manual installation

The CI archive `litecloud-linux.tar.gz` contains the binary, `dist/`, service
and reverse proxy examples, documentation, and license. For a system without
dpkg, create a private service account and adapt the included
`litecloud.service`. It uses `/opt/litecloud` for the application and
`/var/lib/litecloud` for the data directory. This layout differs from the Debian
package, which uses `/var/lib/litecloud/data`. Verify glibc compatibility with
the CI-built binary before using the archive.
