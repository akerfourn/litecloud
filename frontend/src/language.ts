import { useSyncExternalStore } from 'preact/compat';

export type Language = 'en' | 'fr';

const preference = 'litecloud-language';
const listeners = new Set<() => void>();

export function isLanguage(value: unknown): value is Language {
  return value === 'en' || value === 'fr';
}

function savedLanguage(): Language | null {
  try {
    const value = localStorage.getItem(preference);
    if (isLanguage(value)) return value;
  } catch {
    /* The preference is optional when browser storage is unavailable. */
  }
  return null;
}

let browserLanguage = savedLanguage();
let instanceLanguage: Language = 'en';
// Undefined means signed out. A signed-in account stores null to inherit.
let accountLanguage: Language | null | undefined;

export function getLanguage(): Language {
  const preference = accountLanguage === undefined ? browserLanguage : accountLanguage;
  return preference ?? instanceLanguage;
}

function notifyLanguageChange(): void {
  for (const listener of listeners) listener();
}

export function setBrowserLanguage(next: Language | null): void {
  if (next === browserLanguage) return;
  browserLanguage = next;
  try {
    if (next === null) localStorage.removeItem(preference);
    else localStorage.setItem(preference, next);
  } catch {
    /* The language still applies to this page. */
  }
  notifyLanguageChange();
}

export function setInstanceLanguage(next: Language): void {
  if (next === instanceLanguage) return;
  instanceLanguage = next;
  notifyLanguageChange();
}

export function setAccountLanguage(next: Language | null | undefined): void {
  if (next === accountLanguage) return;
  accountLanguage = next;
  notifyLanguageChange();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function useLanguage(): Language {
  return useSyncExternalStore(subscribe, getLanguage);
}

function getBrowserLanguage(): Language | null {
  return browserLanguage;
}

export function useBrowserLanguage(): Language | null {
  return useSyncExternalStore(subscribe, getBrowserLanguage);
}

export function translate(english: string, french: string): string {
  return getLanguage() === 'fr' ? french : english;
}

export function locale(): 'en-US' | 'fr-FR' {
  return getLanguage() === 'fr' ? 'fr-FR' : 'en-US';
}
