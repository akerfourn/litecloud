import assert from 'node:assert/strict';
import { test } from 'node:test';
import { resolveCargo } from './rust-environment.mjs';

test('test_cargo_should_isolate_local_rust_when_present_on_windows', () => {
  const environment = {
    CARGO_HOME: 'C:\\other\\cargo',
    RUSTUP_HOME: 'C:\\other\\rustup',
    Path: 'C:\\Windows;C:\\Node',
    RUST_LOG: 'info',
  };
  const originalEnvironment = { ...environment };
  const localPaths = new Set([
    'C:\\LiteCloud\\.tools\\cargo\\bin\\cargo.exe',
    'C:\\LiteCloud\\.tools\\rustup',
  ]);

  const result = resolveCargo({
    projectDirectory: 'C:\\LiteCloud',
    platform: 'win32',
    environment,
    fileExists: (path) => localPaths.has(path),
  });

  assert.equal(result.command, 'C:\\LiteCloud\\.tools\\cargo\\bin\\cargo.exe');
  assert.deepEqual(result.environment, {
    CARGO_HOME: 'C:\\LiteCloud\\.tools\\cargo',
    RUSTUP_HOME: 'C:\\LiteCloud\\.tools\\rustup',
    Path: 'C:\\LiteCloud\\.tools\\cargo\\bin;C:\\Windows;C:\\Node',
    RUST_LOG: 'info',
  });
  assert.deepEqual(
    environment,
    originalEnvironment,
    'the parent environment must remain unchanged',
  );
});

test('test_cargo_should_find_system_rust_when_no_local_installation_exists', () => {
  const environment = { PATH: '/custom/bin:/usr/bin', CARGO_HOME: '/custom/cargo' };

  const result = resolveCargo({
    projectDirectory: '/project',
    platform: 'linux',
    environment,
    fileExists: () => false,
  });

  assert.equal(result.command, 'cargo');
  assert.deepEqual(
    result.environment,
    environment,
    'explicit user configuration must be preserved',
  );
});

test('test_cargo_should_prepend_local_bin_when_present_on_unix', () => {
  const localPaths = new Set(['/project/.tools/cargo/bin/cargo', '/project/.tools/rustup']);

  const result = resolveCargo({
    projectDirectory: '/project',
    platform: 'linux',
    environment: { PATH: '/usr/bin' },
    fileExists: (path) => localPaths.has(path),
  });

  assert.equal(result.command, '/project/.tools/cargo/bin/cargo');
  assert.deepEqual(result.environment, {
    CARGO_HOME: '/project/.tools/cargo',
    RUSTUP_HOME: '/project/.tools/rustup',
    PATH: '/project/.tools/cargo/bin:/usr/bin',
  });
});

test('test_cargo_should_create_path_when_local_rust_has_no_inherited_path', () => {
  const result = resolveCargo({
    projectDirectory: '/project',
    platform: 'darwin',
    environment: {},
    fileExists: () => true,
  });

  assert.equal(result.environment.PATH, '/project/.tools/cargo/bin');
});

test('test_cargo_should_reject_local_rust_when_rustup_directory_is_missing', () => {
  assert.throws(
    () =>
      resolveCargo({
        projectDirectory: '/project',
        platform: 'linux',
        environment: {},
        fileExists: (path) => path === '/project/.tools/cargo/bin/cargo',
      }),
    {
      name: 'Error',
      message: 'Local Rust is incomplete: .tools/rustup is missing. See docs/development.md.',
    },
  );
});
