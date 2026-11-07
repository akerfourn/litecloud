import { useEffect, useState } from 'preact/hooks';
import { api, errorMessage, HttpError } from './api';

export interface AdminAccount {
  username: string;
  quota: number;
  enabled: boolean;
  is_admin: boolean;
  two_factor_enabled: boolean;
}

export interface AdminUsage {
  used: number | null;
  failed: boolean;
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
    setLoading(true);
    setRefreshing(true);
    setError('');
    setUsage(new Map());

    async function load() {
      const users = await api<AdminAccount[]>('/admin/users', { signal });
      if (signal.aborted) return;
      setAccounts(users);
      setLoading(false);
      for (const user of users) {
        await new Promise((resolve) => setTimeout(resolve, 200));
        if (signal.aborted) return;
        let result: AdminUsage = { used: null, failed: true };
        try {
          const measured = await api<{ used: number }>(
            `/admin/users/${encodeURIComponent(user.username)}/usage`,
            { signal },
          );
          result = { used: measured.used, failed: false };
        } catch (reason: unknown) {
          if (signal.aborted) return;
          if (reason instanceof HttpError && (reason.status === 401 || reason.status === 403))
            throw reason;
        }
        if (signal.aborted) return;
        setUsage((previous) => {
          const next = new Map(previous);
          next.set(user.username, result);
          return next;
        });
      }
    }
    void load()
      .catch((reason: unknown) => {
        if (!signal.aborted) setError(errorMessage(reason));
      })
      .finally(() => {
        if (!signal.aborted) {
          setLoading(false);
          setRefreshing(false);
        }
      });
    return () => controller.abort();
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
