import { useEffect, useState } from 'preact/hooks';
import { fetchServerInfo } from './api';

export function useServerVersion(): string {
  const [version, setVersion] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    const controller = new AbortController();
    void fetchServerInfo(controller.signal)
      .then((info) => {
        if (!controller.signal.aborted) setVersion(info.version);
      })
      .catch(() => {
        if (!controller.signal.aborted) setFailed(true);
      });
    return () => controller.abort();
  }, []);
  let label = 'Version du serveur…';
  if (version !== null) label = `LiteCloud · v${version}`;
  if (failed) label = 'Version indisponible';
  return label;
}
