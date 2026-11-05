import { spawn, spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const projectDirectory = fileURLToPath(new URL('../', import.meta.url));
const platform = process.argv[2] ?? 'linux/amd64';

if (!['linux/amd64', 'linux/arm64'].includes(platform) || process.argv.length > 3) {
  console.error('Usage: npm run package:deb -- [linux/amd64|linux/arm64]');
  process.exitCode = 1;
} else {
  build();
}

function available(command, arguments_) {
  const result = spawnSync(command, arguments_, { cwd: projectDirectory, stdio: 'ignore' });
  return result.error === undefined && result.status === 0;
}

function docker() {
  if (available('docker', ['info', '--format', '{{.OSType}}'])) {
    return { command: 'docker', arguments: [] };
  }
  if (
    process.platform === 'win32' &&
    available('wsl.exe', ['--exec', 'docker', 'info', '--format', '{{.OSType}}'])
  ) {
    const path = spawnSync('wsl.exe', ['--exec', 'wslpath', '-a', '-u', projectDirectory], {
      encoding: 'utf8',
    });
    if (path.error === undefined && path.status === 0 && path.stdout.trim().length > 0) {
      return {
        command: 'wsl.exe',
        arguments: ['--cd', path.stdout.trim(), '--exec', 'docker'],
      };
    }
  }
  throw new Error(
    'Start a Linux Docker engine (Docker Desktop or Docker in the default WSL distribution).',
  );
}

function build() {
  try {
    const runner = docker();
    const child = spawn(
      runner.command,
      [
        ...runner.arguments,
        'build',
        '--platform',
        platform,
        '--file',
        'deploy/Dockerfile.deb',
        '--target',
        'artifact',
        '--output',
        'type=local,dest=target/packages',
        '.',
      ],
      { cwd: projectDirectory, stdio: 'inherit' },
    );
    child.once('error', (error) => {
      console.error(`Cannot start the package builder: ${error.message}`);
      process.exitCode = 1;
    });
    child.once('close', (code) => {
      process.exitCode = code ?? 1;
      if (code === 0) {
        console.log('Debian package: target/packages/');
      }
    });
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
