import { posix, win32 } from 'node:path';

/**
 * Select Cargo and its environment without modifying the parent process.
 * @param {object} options
 * @param {string} options.homeDirectory
 * @param {string} options.platform
 * @param {Record<string, string | undefined>} options.environment
 * @param {(path: string) => boolean} options.fileExists
 * @returns {{ command: string, environment: Record<string, string | undefined> }}
 */
export function resolveCargo({ homeDirectory, platform, environment, fileExists }) {
  const path = platform === 'win32' ? win32 : posix;
  const executable = platform === 'win32' ? 'cargo.exe' : 'cargo';
  let pathKey = 'PATH';
  if (platform === 'win32') {
    pathKey = Object.keys(environment).find((key) => key.toLowerCase() === 'path') ?? 'PATH';
  }

  const inheritedPath = environment[pathKey];
  if (inheritedPath !== undefined && inheritedPath !== '') {
    for (const directory of inheritedPath.split(path.delimiter)) {
      if (directory === '') continue;
      const command = path.join(directory, executable);
      if (fileExists(command)) {
        return { command, environment: { ...environment } };
      }
    }
  }

  let cargoHome = environment.CARGO_HOME;
  if (cargoHome === undefined || cargoHome === '') {
    cargoHome = path.join(homeDirectory, '.cargo');
  }
  const cargoBin = path.join(cargoHome, 'bin');
  const userCargo = path.join(cargoBin, executable);
  if (!fileExists(userCargo)) {
    return { command: executable, environment: { ...environment } };
  }

  let searchPath = cargoBin;
  if (inheritedPath !== undefined && inheritedPath !== '') {
    searchPath += path.delimiter + inheritedPath;
  }

  return {
    command: userCargo,
    environment: {
      ...environment,
      [pathKey]: searchPath,
    },
  };
}
