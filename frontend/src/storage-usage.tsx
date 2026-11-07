import { formatSize } from './api';

interface StorageUsageProps {
  used: number;
  quota: number;
  label: string;
  detailClassName?: string;
  showPercentage?: boolean;
}

export function StorageUsage({
  used,
  quota,
  label,
  detailClassName = 'storage-detail',
  showPercentage = false,
}: StorageUsageProps) {
  let percentage = null;
  if (showPercentage) {
    let text = `${new Intl.NumberFormat('fr-FR', { maximumFractionDigits: 1 }).format((used / quota) * 100)} %`;
    if (used > quota) text = 'Quota dépassé';
    percentage = <span>{text}</span>;
  }
  return (
    <>
      <progress
        max={quota}
        value={Math.min(used, quota)}
        aria-label={label}
        aria-valuetext={`${formatSize(used)} sur ${formatSize(quota)}`}
      />
      <span className={detailClassName}>
        <span>
          <strong>{formatSize(used)}</strong> sur {formatSize(quota)}
        </span>
        {percentage}
      </span>
    </>
  );
}
