import { createContext, type ComponentChildren } from 'preact';
import { useContext, useEffect, useState } from 'preact/hooks';
import { api, errorMessage } from './api';

export interface PreviewSettings {
  image_auto_bytes: number;
  pdf_auto_bytes: number;
  text_auto_bytes: number;
}

interface PreviewPreferences {
  settings: PreviewSettings | null;
  error: string;
  update: (settings: PreviewSettings) => void;
}

const Preferences = createContext<PreviewPreferences>({
  settings: null,
  error: '',
  update: () => undefined,
});

export function PreviewSettingsProvider({
  children,
  initial,
}: {
  children: ComponentChildren;
  initial?: PreviewSettings;
}) {
  const [settings, setSettings] = useState<PreviewSettings | null>(initial ?? null);
  const [error, setError] = useState('');
  useEffect(() => {
    if (initial !== undefined) return;
    const controller = new AbortController();
    void api<PreviewSettings>('/preview-settings', { signal: controller.signal })
      .then((settings) => {
        if (!controller.signal.aborted) setSettings(settings);
      })
      .catch((reason: unknown) => {
        if (!controller.signal.aborted) setError(errorMessage(reason));
      });
    return () => controller.abort();
  }, [initial]);
  function update(settings: PreviewSettings) {
    setSettings(settings);
    setError('');
  }
  return (
    <Preferences.Provider value={{ settings, error, update }}>{children}</Preferences.Provider>
  );
}

export function usePreviewSettings(): PreviewPreferences {
  return useContext(Preferences);
}
