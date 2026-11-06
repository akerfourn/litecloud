import { joinPath, type FileEntry } from './api';

export function parentPath(path: string): string {
  const separator = path.lastIndexOf('/');
  if (separator < 0) return '';
  return path.slice(0, separator);
}

export function isInsideSource(entry: FileEntry, directory: string): boolean {
  return entry.is_directory && (directory === entry.path || directory.startsWith(`${entry.path}/`));
}

export function transferError(entry: FileEntry, directory: string, name: string): string {
  const hasControlCharacter = Array.from(name).some((character) => {
    const code = character.charCodeAt(0);
    return code < 32 || code === 127;
  });
  if (
    name === '' ||
    name === '.' ||
    name === '..' ||
    name.includes('/') ||
    name.includes('\\') ||
    hasControlCharacter
  )
    return 'Saisissez un nom sans séparateur ni caractère de contrôle.';
  if (isInsideSource(entry, directory))
    return 'Un dossier ne peut pas être placé dans lui-même ou dans ses sous-dossiers.';
  if (joinPath(directory, name) === entry.path)
    return 'Choisissez un autre dossier ou un nouveau nom.';
  return '';
}
