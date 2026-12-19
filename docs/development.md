# Development

[Français](fr/development.md)

Install Rust stable with rustfmt and Clippy, Node 24.15 or later in the 24.x
series, and npm 11.x. The Rust toolchain and components are selected by
`rust-toolchain.toml`. The Volta versions are declared in `package.json`. Use
`npm ci` from the repository root to install the locked dependencies.

The npm overrides in `package.json` keep the lint toolchain on a patched
`minimatch` and let the development toolchain's prerendering plugin use a
version of `node-html-parser` that supports a patched `css-what`. Revisit the
overrides when upstream dependencies resolve to patched versions on their own.
[minimatch advisory](https://github.com/advisories/GHSA-3924-r96c-gp9w) ·
[css-what advisory](https://github.com/advisories/GHSA-4x64-245j-54h4).

## Windows

Install MSVC x64/x86 and a Windows SDK using the Visual Studio Build Tools
**Desktop development with C++** workload. Install Rust with the
[official x64 rustup installer](https://rust-lang.org/tools/install/) and accept
the MSVC toolchain. Open a new terminal and check the tools:

```powershell
rustup show
rustc --version
cargo --version
node --version
npm --version
```

A standard PowerShell session can lack `cl.exe` on its PATH even when Rust can
find the Build Tools. If linking fails with an error for `link.exe` or
`kernel32.lib`, check the MSVC and SDK components in Visual Studio Installer. If
PowerShell blocks `npm.ps1`, use `npm.cmd`.

## Linux and macOS

Install Rust with rustup and the platform C linker. Use your distribution's
build tools on Linux or Xcode command line tools on macOS. Use the same npm
commands on all platforms. Build Linux release binaries on a Linux builder or
with a separate cross-compilation toolchain. Build the Debian package on a
development machine with Docker. [Linux deployment](deployment.md).

## Rust toolchain

The npm scripts find Cargo on `PATH` or in the user's Cargo bin directory
(`$CARGO_HOME/bin` when set, otherwise the platform default under `.cargo`). The
Cargo wrapper adds this directory to the child process only if needed and
preserves the installed Rust configuration.

Cargo's `rust-version` declares the minimum compiler version. The stable
compiler can advance independently of the dependencies in `Cargo.lock`. Use
`rustup update stable` to update the shared compiler.

```sh
npm run cargo -- --version
npm run cargo -- test --workspace --locked
```

## Run and check

In a source checkout, use the quick start in `README.md` for both development
servers or a compiled preview. The proxy target is set in
`frontend/vite.config.ts`. Vite uses a strict port so it fails visibly if
another process owns the port. If `LITECLOUD_WEB_DIR` points to a missing
directory, build the web interface with `npm run build:web` and verify the path,
or unset the variable for API-only development.

```sh
npm run check
npm run build
```

Individual checks are `npm run format:check`, `npm run lint`,
`npm run typecheck`, `npm test`, and `npm run check:server`. Use
`npm run format` to apply Prettier and rustfmt. Verify a running backend at
<http://127.0.0.1:8080/healthz> and <http://127.0.0.1:8080/api/v1/server>. The
tests use local fixtures after the dependencies are installed.

On Windows, clear the web directory setting for the current PowerShell session
with `Remove-Item Env:LITECLOUD_WEB_DIR -ErrorAction SilentlyContinue`. On Linux
or macOS, use `unset LITECLOUD_WEB_DIR`. Restart the local backend after
changing this setting or editing Rust code, then reload the browser.

## Optional browser check

```sh
npm run build:web
npm run check:ui
```

The check uses an installed Chrome or Chromium in headless mode, with an
isolated browser profile and a local server that serves fixture data. Set
`LITECLOUD_CHROME` to override browser discovery. Screenshots are written to
`.cache/ui-check/`, and the temporary profile is deleted when the check ends.

Run `npm run check:ui -- --dev` to serve the application with Vite instead of
the compiled web build. Both modes exercise responsive file views, previews,
settings, administration and profile flows, account links, trash, and public
sharing. Link and clipboard checks use fixture values. Backend integration tests
and the
[Nextcloud client checklist](nextcloud-compatibility.md#client-validation) cover
the other verification layers.

## Continuous integration

GitHub Actions runs backend checks on Linux and Windows. It checks frontend
formatting, lint, types, tests and build on Linux. It produces downloadable
Linux artifacts. [Install on a server](deployment.md).
