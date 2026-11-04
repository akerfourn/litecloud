import { useEffect, useState } from 'preact/hooks';
import { api, formatSize } from './api';
import { Icon } from './icons';

interface Quota {
  used: number;
  quota: number;
}

export function QuotaMeter({ revision }: { revision: number }) {
  const [quota, setQuota] = useState<Quota | null>(null);
  const [error, setError] = useState(false);
  const [retry, setRetry] = useState(0);
  useEffect(() => {
    const controller = new AbortController();
    const timer = setTimeout(() => {
      void api<Quota>('/quota', { signal: controller.signal })
        .then((value) => {
          if (!controller.signal.aborted) {
            setQuota(value);
            setError(false);
          }
        })
        .catch(() => {
          if (!controller.signal.aborted) setError(true);
        });
    }, 800);
    return () => {
      clearTimeout(timer);
      controller.abort();
    };
  }, [revision, retry]);
  function refresh() {
    setRetry((value) => value + 1);
  }
  let content = <span className="storage-detail">Calcul de l'espace utilisé…</span>;
  if (quota !== null)
    content = (
      <>
        <progress
          max={quota.quota}
          value={Math.min(quota.used, quota.quota)}
          aria-label="Espace de stockage utilisé"
        />
        <span className="storage-detail">
          <strong>{formatSize(quota.used)}</strong> sur {formatSize(quota.quota)}
        </span>
      </>
    );
  if (error)
    content = (
      <button className="storage-retry" onClick={refresh}>
        Réessayer le calcul de l'espace
      </button>
    );
  return (
    <section className="storage-meter">
      <div>
        <Icon name="cloud" />
        <span>Votre espace</span>
      </div>
      {content}
      <p>Un coin pour ce qui compte.</p>
    </section>
  );
}
