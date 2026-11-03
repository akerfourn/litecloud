export interface ServerInfo {
  name: string;
  version: string;
}

function isServerInfo(value: unknown): value is ServerInfo {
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
    throw new Error(`Le serveur a retourné une erreur HTTP ${response.status}.`);
  }

  const payload: unknown = await response.json();
  if (!isServerInfo(payload)) {
    throw new Error('La réponse du serveur est invalide.');
  }

  return payload;
}
