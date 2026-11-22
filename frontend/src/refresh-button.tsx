import { translate, useLanguage } from './language';
import { useEffect, useRef, useState } from 'preact/hooks';
import { Icon } from './icons';

interface RefreshButtonProps {
  loading: boolean;
  label: string;
  onRefresh: () => void;
  compact?: boolean;
}

export function RefreshButton({ loading, label, onRefresh, compact = false }: RefreshButtonProps) {
  useLanguage();
  const [feedback, setFeedback] = useState(loading);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  function indicateRefresh() {
    clearTimeout(timer.current);
    setFeedback(true);
    timer.current = setTimeout(() => setFeedback(false), 650);
  }
  useEffect(() => {
    if (loading) indicateRefresh();
  }, [loading]);
  useEffect(() => () => clearTimeout(timer.current), []);
  function refresh() {
    indicateRefresh();
    onRefresh();
  }
  const active = loading || feedback;
  let className = 'refresh-button';
  let caption = <span>{translate('Refresh', 'Actualiser')}</span>;
  let status = '';
  let title = label;
  if (compact) {
    className += ' icon-button';
    caption = <></>;
  }
  if (active) {
    status = translate('Refreshing…', 'Actualisation en cours…');
    title = status;
  }
  return (
    <button
      className={className}
      onClick={refresh}
      disabled={active}
      aria-label={label}
      aria-busy={active}
      data-loading={active}
      title={title}
    >
      <Icon name="refresh" />
      {caption}
      <span className="sr-only" role="status">
        {status}
      </span>
    </button>
  );
}
