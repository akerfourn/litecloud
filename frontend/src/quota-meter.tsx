import { translate, useLanguage } from './language';
import { useEffect, useState } from 'preact/hooks';
import { api, type StorageSnapshot } from './api';
import { Icon } from './icons';
import { StorageUsage } from './storage-usage';

interface Quota extends StorageSnapshot {
  quota: number;
}

export function QuotaMeter({ revision }: { revision: number }) {
  useLanguage();
  const [quota, setQuota] = useState<Quota | null>(null);
  const [error, setError] = useState(false);
  const [retry, setRetry] = useState(0);
  useEffect(() => {
    const controller = new AbortController();
    let timer: ReturnType<typeof setTimeout> | undefined;
    let delay = 2000;
    let inFlight = false;
    async function load() {
      if (controller.signal.aborted || document.hidden || inFlight) return;
      inFlight = true;
      try {
        const value = await api<Quota>('/quota', { signal: controller.signal });
        if (controller.signal.aborted) return;
        setQuota(value);
        setError(false);
        if (value.size_status !== 'ready') {
          timer = setTimeout(() => void load(), delay);
          delay = Math.min(delay * 2, 10000);
        }
      } catch {
        if (!controller.signal.aborted) setError(true);
      } finally {
        inFlight = false;
      }
    }
    function visibilityChanged() {
      clearTimeout(timer);
      if (!document.hidden) void load();
    }
    document.addEventListener('visibilitychange', visibilityChanged);
    void load();
    return () => {
      clearTimeout(timer);
      document.removeEventListener('visibilitychange', visibilityChanged);
      controller.abort();
    };
  }, [revision, retry]);
  function refresh() {
    setRetry((value) => value + 1);
  }
  let content = (
    <span className="storage-detail">
      {translate('Calculating storage usage…', "Calcul de l'espace utilisé…")}
    </span>
  );
  if (quota !== null && quota.used !== null)
    content = (
      <StorageUsage
        used={quota.used}
        quota={quota.quota}
        trash={quota.trash ?? 0}
        transfers={quota.transfers ?? 0}
        sizeStatus={quota.size_status}
        label={translate('Storage used', 'Espace de stockage utilisé')}
      />
    );
  let failure = null;
  if (error)
    failure = (
      <button className="storage-retry" onClick={refresh}>
        {translate('Retry the storage calculation', "Réessayer le calcul de l'espace")}
      </button>
    );
  return (
    <section className="storage-meter">
      <div>
        <Icon name="cloud" />
        <span>{translate('Your storage', 'Votre espace')}</span>
      </div>
      {content}
      {failure}
      <p>{translate('Your account storage quota.', 'Un coin pour ce qui compte.')}</p>
    </section>
  );
}
