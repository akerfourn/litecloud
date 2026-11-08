import { useEffect, useState } from 'preact/hooks';
import { api, errorMessage, HttpError, type StorageSnapshot } from './api';

export interface AdminAccount {
  username: string;
  quota: number;
  enabled: boolean;
  is_admin: boolean;
  two_factor_enabled: boolean;
}

export interface AdminUsage extends StorageSnapshot {
  failed: boolean;
}

interface AccountResponse extends AdminAccount {
  usage: StorageSnapshot;
}

interface AdminAccountsState {
  accounts: AdminAccount[];
  usage: ReadonlyMap<string, AdminUsage>;
  loading: boolean;
  refreshing: boolean;
  error: string;
  refresh: () => void;
  updateQuota: (username: string, quota: number) => void;
}

export function useAdminAccounts(): AdminAccountsState {
  const [accounts, setAccounts] = useState<AdminAccount[]>([]);
  const [usage, setUsage] = useState<Map<string, AdminUsage>>(() => new Map());
  const [loading, setLoading] = useState(true);
  const [refreshing, setRefreshing] = useState(true);
  const [error, setError] = useState('');
  const [revision, setRevision] = useState(0);

  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let delay = 2000;
    let inFlight = false;

    async function load() {
      if (signal.aborted || document.hidden || inFlight) return;
      inFlight = true;
      setRefreshing(true);
      try {
        const users = await api<AccountResponse[]>('/admin/users', { signal });
        if (signal.aborted) return;
        setAccounts(users);
        setUsage(new Map(users.map((user) => [user.username, { ...user.usage, failed: false }])));
        setError('');
        if (users.some((user) => user.usage.size_status !== 'ready')) {
          timer = setTimeout(() => void load(), delay);
          delay = Math.min(delay * 2, 10000);
        }
      } catch (reason: unknown) {
        if (signal.aborted) return;
        setError(errorMessage(reason));
        if (reason instanceof HttpError && (reason.status === 401 || reason.status === 403)) {
          setAccounts([]);
          setUsage(new Map());
        }
      } finally {
        inFlight = false;
        if (!signal.aborted) {
          setLoading(false);
          setRefreshing(false);
        }
      }
    }
    function visibilityChanged() {
      clearTimeout(timer);
      if (!document.hidden) void load();
    }
    document.addEventListener('visibilitychange', visibilityChanged);
    void load();
    return () => {
      controller.abort();
      clearTimeout(timer);
      document.removeEventListener('visibilitychange', visibilityChanged);
    };
  }, [revision]);

  function refresh() {
    setRevision((value) => value + 1);
  }
  function updateQuota(username: string, quota: number) {
    setAccounts((users) =>
      users.map((user) => {
        if (user.username === username) return { ...user, quota };
        return user;
      }),
    );
  }
  return { accounts, usage, loading, refreshing, error, refresh, updateQuota };
}
