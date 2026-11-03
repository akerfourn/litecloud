import { useEffect, useState } from 'preact/hooks';
import { fetchServerInfo, type ServerInfo } from './api';

export type ServerConnection =
  | { status: 'loading' }
  | { status: 'ready'; info: ServerInfo }
  | { status: 'error'; message: string };

export function useServerInfo(): ServerConnection {
  const [connection, setConnection] = useState<ServerConnection>({ status: 'loading' });

  useEffect(() => {
    const controller = new AbortController();

    async function loadServerInfo() {
      try {
        const info = await fetchServerInfo(controller.signal);
        if (!controller.signal.aborted) {
          setConnection({ status: 'ready', info });
        }
      } catch (error: unknown) {
        if (controller.signal.aborted) {
          return;
        }

        let message = 'Impossible de joindre le serveur.';
        if (error instanceof Error) {
          message = error.message;
        }
        setConnection({ status: 'error', message });
      }
    }

    void loadServerInfo();
    return () => controller.abort();
  }, []);

  return connection;
}
