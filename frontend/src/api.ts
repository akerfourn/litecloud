import { getLanguage, isLanguage, locale, translate, type Language } from './language';
export interface ServerInfo {
  name: string;
  version: string;
  default_language: Language;
}

export interface User {
  id: string;
  username: string;
  quota: number;
  is_admin: boolean;
  two_factor_enabled: boolean;
  can_admin: boolean;
  preferred_language: Language | null;
}

export interface LoginChallenge {
  two_factor_required: true;
  challenge: string;
}

export type SizeStatus = 'ready' | 'pending' | 'stale';

export interface StorageSnapshot {
  used: number | null;
  files: number | null;
  trash: number | null;
  transfers: number | null;
  size_status: SizeStatus;
}

export interface FileEntry {
  id: number;
  name: string;
  path: string;
  is_directory: boolean;
  size: number;
  size_status?: SizeStatus;
  modified: number;
  etag: string;
  shared?: boolean;
}

export interface FolderSize {
  path: string;
  size: number;
  size_status: SizeStatus;
  etag: string | null;
}

export interface TrashEntry {
  id: string;
  path: string;
  deleted_at: number;
}

export interface AppToken {
  id: number;
  name: string;
  created_at: number;
}

export class HttpError extends Error {
  public readonly status: number;
  constructor(status: number, message: string) {
    super(message);
    this.status = status;
    this.name = 'HttpError';
  }
}

export function formString(data: FormData, name: string): string {
  const value = data.get(name);
  if (typeof value === 'string') return value;
  return '';
}

export function errorMessage(error: unknown): string {
  if (error instanceof HttpError) return error.message;
  if (error instanceof Error && error.name === 'AbortError')
    return translate('Operation cancelled.', 'Opération annulée.');
  return translate(
    'The server is unavailable or the connection was interrupted.',
    'Le serveur est indisponible ou la connexion a été interrompue.',
  );
}

export function responseError(payload: unknown, status: number): string {
  if (
    typeof payload === 'object' &&
    payload !== null &&
    'error' in payload &&
    typeof payload.error === 'string'
  )
    return payload.error;
  return translate(
    `The operation failed (HTTP ${status}).`,
    `L'opération a échoué (HTTP ${status}).`,
  );
}

export async function api<T>(path: string, options: RequestInit = {}): Promise<T> {
  const headers = new Headers(options.headers);
  headers.set('Accept', 'application/json');
  headers.set('Accept-Language', getLanguage());
  if (options.body !== undefined) headers.set('Content-Type', 'application/json');
  if (options.method !== undefined && options.method !== 'GET')
    headers.set('X-LiteCloud-Request', '1');
  const signals = [AbortSignal.timeout(30000)];
  if (options.signal !== null && options.signal !== undefined) signals.push(options.signal);
  const response = await fetch(`/api/v1${path}`, {
    ...options,
    headers,
    credentials: 'same-origin',
    signal: AbortSignal.any(signals),
  });
  if (response.status === 401 && path !== '/auth/login')
    window.dispatchEvent(new Event('litecloud-session-expired'));
  if (response.status === 204) return undefined as T;
  const body = await response.text();
  let payload: unknown = null;
  if (body !== '') {
    try {
      payload = JSON.parse(body) as unknown;
    } catch {
      if (response.ok)
        throw new HttpError(
          502,
          translate(
            'The server response could not be read.',
            'La réponse du serveur est illisible.',
          ),
        );
    }
  }
  if (!response.ok) throw new HttpError(response.status, responseError(payload, response.status));
  if (body === '') {
    if (options.method === undefined || options.method === 'GET')
      throw new HttpError(
        502,
        translate('The server returned an empty response.', 'La réponse du serveur est vide.'),
      );
    return undefined as T;
  }
  return payload as T;
}

export function post<T>(path: string, body: unknown): Promise<T> {
  return api<T>(path, { method: 'POST', body: JSON.stringify(body) });
}

export function joinPath(parent: string, name: string): string {
  if (parent === '') return name;
  return `${parent}/${name}`;
}

export function formatSize(size: number): string {
  const units = [
    translate('B', 'o'),
    translate('KiB', 'Kio'),
    translate('MiB', 'Mio'),
    translate('GiB', 'Gio'),
    translate('TiB', 'Tio'),
  ];
  let unit = 0;
  while (size >= 1024 && unit < units.length - 1) {
    size /= 1024;
    unit += 1;
  }
  return `${new Intl.NumberFormat(locale(), { maximumFractionDigits: 1 }).format(size)} ${units[unit] ?? units[0]}`;
}

function isServerInfo(value: unknown): value is Omit<ServerInfo, 'default_language'> & {
  default_language?: unknown;
} {
  return (
    typeof value === 'object' &&
    value !== null &&
    'name' in value &&
    typeof value.name === 'string' &&
    value.name.length > 0 &&
    'version' in value &&
    typeof value.version === 'string' &&
    value.version.length > 0
  );
}

export async function fetchServerInfo(signal: AbortSignal): Promise<ServerInfo> {
  const response = await fetch('/api/v1/server', {
    headers: { Accept: 'application/json' },
    signal: AbortSignal.any([signal, AbortSignal.timeout(5000)]),
  });

  if (!response.ok) {
    throw new Error(
      translate(
        `The server returned HTTP ${response.status}.`,
        `Le serveur a retourné une erreur HTTP ${response.status}.`,
      ),
    );
  }

  const payload: unknown = await response.json();
  if (!isServerInfo(payload)) {
    throw new Error(translate('Invalid server response.', 'La réponse du serveur est invalide.'));
  }

  return {
    ...payload,
    default_language: isLanguage(payload.default_language) ? payload.default_language : 'en',
  };
}
