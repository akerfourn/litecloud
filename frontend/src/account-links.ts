import { locale, translate } from './language';
export type LinkPurpose = 'invite' | 'password_reset';

export interface AccountLink {
  id: string;
  purpose: LinkPurpose;
  username: string;
  quota: number;
  created_at: number;
  expires_at: number;
  second_factor_required: boolean;
}

export interface IssuedAccountLink {
  url: string;
  expires_at: number;
}

export type AccountLinkAction =
  | { kind: 'invite' }
  | { kind: 'password_reset'; username: string }
  | { kind: 'revoke'; link: AccountLink };

export function accessToken(fragment: string): string | null {
  if (!fragment.startsWith('#')) return null;
  const parameters = new URLSearchParams(fragment.replace(/^#/, ''));
  if (parameters.size !== 1) return null;
  const token = parameters.get('token');
  if (token === null || !/^[a-f0-9]{64}$/.test(token)) return null;
  return token;
}

export function linkPurpose(purpose: LinkPurpose): string {
  if (purpose === 'invite') return 'Invitation';
  return translate('Password reset', 'Réinitialisation');
}

export function linkExpiry(timestamp: number): string {
  return new Date(timestamp * 1000).toLocaleString(locale(), {
    dateStyle: 'medium',
    timeStyle: 'short',
  });
}
