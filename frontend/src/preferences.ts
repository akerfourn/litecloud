import { useEffect, useState } from 'preact/hooks';
import type { FileView } from './file-types';

function read(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function write(key: string, value: string): void {
  try {
    localStorage.setItem(key, value);
  } catch {
    /* Storage may be unavailable in private browsing. */
  }
}

export function useFileView() {
  const [view, setView] = useState<FileView>(() => {
    if (read('litecloud-view') === 'grid') return 'grid';
    return 'list';
  });
  useEffect(() => write('litecloud-view', view), [view]);
  return [view, setView] as const;
}

export function useTheme() {
  const [dark, setDark] = useState(() => {
    const saved = read('litecloud-theme');
    if (saved !== null) return saved === 'dark';
    return matchMedia('(prefers-color-scheme: dark)').matches;
  });
  useEffect(() => {
    let theme = 'light';
    if (dark) theme = 'dark';
    document.documentElement.dataset.theme = theme;
  }, [dark]);
  function toggle() {
    setDark((previous) => {
      let theme = 'dark';
      if (previous) theme = 'light';
      write('litecloud-theme', theme);
      return !previous;
    });
  }
  return { dark, toggle };
}
