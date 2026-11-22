import { locale, translate } from './language';
export interface ShareLink {
  id: number;
  entry_id: number;
  name: string;
  path: string;
  size: number;
  password_protected: boolean;
  starts_at: number | null;
  expires_at: number | null;
  created_at: number;
  status: 'active' | 'scheduled' | 'expired' | 'suspended';
  url: string;
}

export interface SharePeriod {
  starts_at: number | null;
  expires_at: number | null;
}

export function localShareDate(timestamp: number | null): string {
  if (timestamp === null) return '';
  const date = new Date(timestamp * 1000);
  const year = String(date.getFullYear()).padStart(4, '0');
  const month = String(date.getMonth() + 1).padStart(2, '0');
  const day = String(date.getDate()).padStart(2, '0');
  const hour = String(date.getHours()).padStart(2, '0');
  const minute = String(date.getMinutes()).padStart(2, '0');
  return `${year}-${month}-${day}T${hour}:${minute}`;
}

function parseDate(value: string): number | null | undefined {
  if (value === '') return null;
  if (!/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}$/.test(value)) return undefined;
  const seconds = new Date(value).getTime() / 1000;
  if (
    !Number.isFinite(seconds) ||
    seconds < 0 ||
    seconds > 253402300799 ||
    localShareDate(seconds) !== value
  )
    return undefined;
  return seconds;
}

export function sharePeriod(
  start: string,
  end: string,
  previous?: SharePeriod,
): SharePeriod | string {
  let starts_at = parseDate(start);
  let expires_at = parseDate(end);
  if (starts_at === undefined || expires_at === undefined)
    return translate(
      'Enter a valid local date and time.',
      'Indiquez une date et une heure locales valides.',
    );
  if (previous !== undefined) {
    if (start === localShareDate(previous.starts_at)) starts_at = previous.starts_at;
    if (end === localShareDate(previous.expires_at)) expires_at = previous.expires_at;
  }
  if (starts_at !== null && expires_at !== null && starts_at >= expires_at)
    return translate(
      'The share must end after it starts.',
      'La fin du partage doit être postérieure au début.',
    );
  return { starts_at, expires_at };
}

export function shareDateLabel(value: number | null, empty: string): string {
  if (value === null) return empty;
  return new Date(value * 1000).toLocaleString(locale(), {
    dateStyle: 'medium',
    timeStyle: 'short',
  });
}

export function shareStatus(share: ShareLink): string {
  if (share.status === 'suspended') return translate('Suspended', 'Suspendu');
  if (share.status === 'expired') return translate('Expired', 'Expiré');
  if (share.status === 'scheduled') return translate('Scheduled', 'Programmé');
  return translate('Active', 'Actif');
}
