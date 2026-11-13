import { spawn } from 'node:child_process';
import { existsSync } from 'node:fs';
import { constants, homedir } from 'node:os';
import { fileURLToPath } from 'node:url';
import { resolveCargo } from './rust-environment.mjs';

const projectDirectory = fileURLToPath(new URL('../', import.meta.url));

function runCargo() {
  const { command, environment } = resolveCargo({
    homeDirectory: homedir(),
    platform: process.platform,
    environment: process.env,
    fileExists: existsSync,
  });
  const child = spawn(command, process.argv.slice(2), {
    cwd: projectDirectory,
    env: environment,
    stdio: 'inherit',
  });

  function interrupt() {
    // Windows delivers console Ctrl+C to Cargo as well as this wrapper.
    if (process.platform !== 'win32') {
      child.kill('SIGINT');
    }
  }

  function terminate() {
    child.kill('SIGTERM');
  }

  process.on('SIGINT', interrupt);
  process.on('SIGTERM', terminate);

  let hasChildError = false;
  child.once('error', (error) => {
    hasChildError = true;
    if (error.code === 'ENOENT') {
      console.error('Rust is not installed. See docs/development.md to install it with rustup.');
    } else {
      console.error(`Cannot start Cargo: ${error.message}`);
    }
    process.exitCode = 1;
  });

  child.once('close', (code, signal) => {
    process.off('SIGINT', interrupt);
    process.off('SIGTERM', terminate);

    if (hasChildError) {
      return;
    }

    if (signal !== null) {
      process.exitCode = 128 + (constants.signals[signal] ?? 0);
      return;
    }
    process.exitCode = code ?? 1;
  });
}

try {
  runCargo();
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
