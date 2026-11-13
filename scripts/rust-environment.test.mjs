import assert from 'node:assert/strict';
import { test } from 'node:test';
import { resolveCargo } from './rust-environment.mjs';

test('test_cargo_should_prefer_the_windows_path_and_preserve_user_configuration', () => {
  const environment = {
    CARGO_HOME: 'C:\\shared\\cargo',
    RUSTUP_HOME: 'C:\\shared\\rustup',
    Path: 'C:\\Windows;C:\\Rust\\bin;C:\\other\\bin',
  };
  const originalEnvironment = { ...environment };
  const executables = new Set(['C:\\Rust\\bin\\cargo.exe', 'C:\\other\\bin\\cargo.exe']);

  const result = resolveCargo({
    homeDirectory: 'C:\\Users\\Fixture',
    platform: 'win32',
    environment,
    fileExists: (path) => executables.has(path),
  });

  assert.equal(result.command, 'C:\\Rust\\bin\\cargo.exe');
  assert.deepEqual(result.environment, originalEnvironment);
  assert.deepEqual(
    environment,
    originalEnvironment,
    'the parent environment must remain unchanged',
  );
});

test('test_cargo_should_find_the_windows_user_installation_when_the_path_is_stale', () => {
  const environment = { Path: 'C:\\Windows;C:\\Node', RUST_LOG: 'info' };
  const originalEnvironment = { ...environment };
  const globalCargo = 'C:\\Users\\Fixture\\.cargo\\bin\\cargo.exe';

  const result = resolveCargo({
    homeDirectory: 'C:\\Users\\Fixture',
    platform: 'win32',
    environment,
    fileExists: (path) => path === globalCargo,
  });

  assert.equal(result.command, globalCargo);
  assert.deepEqual(result.environment, {
    Path: 'C:\\Users\\Fixture\\.cargo\\bin;C:\\Windows;C:\\Node',
    RUST_LOG: 'info',
  });
  assert.deepEqual(
    environment,
    originalEnvironment,
    'the parent environment must remain unchanged',
  );
});

test('test_cargo_should_respect_an_explicit_cargo_home_without_replacing_rustup_home', () => {
  const environment = {
    CARGO_HOME: '/shared/cargo',
    RUSTUP_HOME: '/shared/rustup',
    PATH: '/usr/bin',
  };

  const result = resolveCargo({
    homeDirectory: '/home/fixture',
    platform: 'linux',
    environment,
    fileExists: (path) => path === '/shared/cargo/bin/cargo',
  });

  assert.equal(result.command, '/shared/cargo/bin/cargo');
  assert.deepEqual(result.environment, { ...environment, PATH: '/shared/cargo/bin:/usr/bin' });
});

test('test_cargo_should_use_the_unix_path_before_the_user_installation', () => {
  const environment = { PATH: '/usr/local/bin:/usr/bin' };
  const executables = new Set(['/usr/bin/cargo', '/home/fixture/.cargo/bin/cargo']);

  const result = resolveCargo({
    homeDirectory: '/home/fixture',
    platform: 'linux',
    environment,
    fileExists: (path) => executables.has(path),
  });

  assert.equal(result.command, '/usr/bin/cargo');
  assert.deepEqual(result.environment, environment);
});

test('test_cargo_should_make_the_user_bin_available_to_subcommands_without_an_inherited_path', () => {
  const result = resolveCargo({
    homeDirectory: '/Users/fixture',
    platform: 'darwin',
    environment: {},
    fileExists: (path) => path === '/Users/fixture/.cargo/bin/cargo',
  });

  assert.equal(result.command, '/Users/fixture/.cargo/bin/cargo');
  assert.deepEqual(result.environment, { PATH: '/Users/fixture/.cargo/bin' });
});

test('test_cargo_should_leave_missing_rust_to_the_wrapper_error_without_selecting_project_tools', () => {
  const environment = { PATH: '/usr/bin' };

  const result = resolveCargo({
    homeDirectory: '/home/fixture',
    platform: 'linux',
    environment,
    fileExists: (path) => path === '/project/.tools/cargo/bin/cargo',
  });

  assert.equal(result.command, 'cargo');
  assert.deepEqual(result.environment, environment);
});
