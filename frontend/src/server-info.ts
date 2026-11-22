import { setInstanceLanguage, type Language } from './language';
import { useEffect, useState } from 'preact/hooks';
import { fetchServerInfo } from './api';

export function useServerInfo() {
  const [version, setVersion] = useState<string | null>();
  const [defaultLanguage, setDefaultLanguage] = useState<Language>('en');
  function updateDefaultLanguage(language: Language) {
    setDefaultLanguage(language);
    setInstanceLanguage(language);
  }
  useEffect(() => {
    const controller = new AbortController();
    void fetchServerInfo(controller.signal)
      .then((info) => {
        if (controller.signal.aborted) return;
        updateDefaultLanguage(info.default_language);
        setVersion(info.version);
      })
      .catch(() => {
        if (!controller.signal.aborted) setVersion(null);
      });
    return () => controller.abort();
  }, []);
  return { version, defaultLanguage, updateDefaultLanguage };
}
