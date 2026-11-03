import { posix, win32 } from 'node:path';

/**
 * Select Cargo and its environment without modifying the parent process.
 * @param {object} options
 * @param {string} options.projectDirectory
 * @param {string} options.platform
 * @param {Record<string, string | undefined>} options.environment
 * @param {(path: string) => boolean} options.fileExists
 * @returns {{ command: string, environment: Record<string, string | undefined> }}
 */
export function resolveCargo({ projectDirectory, platform, environment, fileExists }) {
  const path = platform === 'win32' ? win32 : posix;
  const executable = platform === 'win32' ? 'cargo.exe' : 'cargo';
  const cargoHome = path.join(projectDirectory, '.tools', 'cargo');
  const rustupHome = path.join(projectDirectory, '.tools', 'rustup');
  const cargoBin = path.join(cargoHome, 'bin');
  const localCargo = path.join(cargoBin, executable);

  if (!fileExists(localCargo)) {
    return { command: executable, environment: { ...environment } };
  }

  if (!fileExists(rustupHome)) {
    throw new Error('Local Rust is incomplete: .tools/rustup is missing. See docs/development.md.');
  }

  let pathKey = 'PATH';
  if (platform === 'win32') {
    pathKey = Object.keys(environment).find((key) => key.toLowerCase() === 'path') ?? 'PATH';
  }

  let searchPath = cargoBin;
  const inheritedPath = environment[pathKey];
  if (inheritedPath !== undefined && inheritedPath !== '') {
    searchPath += path.delimiter + inheritedPath;
  }

  return {
    command: localCargo,
    environment: {
      ...environment,
      CARGO_HOME: cargoHome,
      RUSTUP_HOME: rustupHome,
      [pathKey]: searchPath,
    },
  };
}
