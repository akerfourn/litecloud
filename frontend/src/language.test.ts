import { afterEach, expect, it, vi } from 'vitest';
import {
  getLanguage,
  locale,
  setAccountLanguage,
  setBrowserLanguage,
  setInstanceLanguage,
  translate,
} from './language';

afterEach(() => {
  setAccountLanguage(undefined);
  setBrowserLanguage(null);
  setInstanceLanguage('en');
  vi.unstubAllGlobals();
});

it('defaults to English and persists the selected language for later visits', async () => {
  const stored = new Map<string, string>();
  vi.stubGlobal('localStorage', {
    getItem: (key: string) => stored.get(key) ?? null,
    setItem: (key: string, value: string) => stored.set(key, value),
    removeItem: (key: string) => stored.delete(key),
  });

  expect(getLanguage()).toBe('en');
  expect(translate('Files', 'Fichiers')).toBe('Files');
  expect(locale()).toBe('en-US');

  setBrowserLanguage('fr');

  expect(translate('Files', 'Fichiers')).toBe('Fichiers');
  expect(locale()).toBe('fr-FR');
  vi.resetModules();
  const reloaded = await import('./language');
  expect(reloaded.getLanguage()).toBe('fr');
});

it('uses the account and browser preferences in their own scopes', () => {
  setInstanceLanguage('fr');
  expect(getLanguage()).toBe('fr');
  setBrowserLanguage('en');
  expect(getLanguage()).toBe('en');

  setAccountLanguage(null);
  expect(getLanguage()).toBe('fr');
  setAccountLanguage('en');
  expect(getLanguage()).toBe('en');
  setInstanceLanguage('en');
  setAccountLanguage('fr');
  expect(getLanguage()).toBe('fr');

  setAccountLanguage(undefined);
  expect(getLanguage()).toBe('en');
  setBrowserLanguage(null);
  setInstanceLanguage('fr');
  expect(getLanguage()).toBe('fr');
});
