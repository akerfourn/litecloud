import { locale, translate, useLanguage } from './language';
import { formatSize, type SizeStatus } from './api';
import './storage-usage.css';

interface StorageUsageProps {
  used: number;
  quota: number;
  label: string;
  detailClassName?: string;
  showPercentage?: boolean;
  trash?: number;
  transfers?: number;
  sizeStatus?: SizeStatus;
}

export function StorageUsage({
  used,
  quota,
  label,
  detailClassName = 'storage-detail',
  showPercentage = false,
  trash = 0,
  transfers = 0,
  sizeStatus = 'ready',
}: StorageUsageProps) {
  useLanguage();
  const files = Math.max(0, used - trash - transfers);
  let filesEnd = 0;
  let trashEnd = 0;
  if (used > 0) {
    filesEnd = (files / used) * 100;
    trashEnd = ((files + trash) / used) * 100;
  }
  let prefix = '';
  let title: string | undefined;
  if (sizeStatus !== 'ready') {
    prefix = '≈ ';
    title = translate(
      'Last measured value, updating in the background.',
      'Dernière mesure conservée ; actualisation en arrière-plan.',
    );
  }
  let legend = null;
  if (trash > 0 || transfers > 0)
    legend = <StorageLegend files={files} trash={trash} transfers={transfers} />;
  let percentage = null;
  if (showPercentage) {
    let text = `${new Intl.NumberFormat(locale(), { maximumFractionDigits: 1 }).format((used / quota) * 100)} %`;
    if (used > quota) text = translate('Over quota', 'Quota dépassé');
    percentage = <span>{text}</span>;
  }
  return (
    <>
      <progress
        className="storage-usage-bar"
        style={{ '--usage-files-end': `${filesEnd}%`, '--usage-trash-end': `${trashEnd}%` }}
        max={quota}
        value={Math.min(used, quota)}
        aria-label={label}
        aria-valuetext={translate(
          `${prefix}${formatSize(used)} of ${formatSize(quota)}, including ${formatSize(trash)} in trash and ${formatSize(transfers)} in transfers`,
          `${prefix}${formatSize(used)} sur ${formatSize(quota)}, dont ${formatSize(trash)} dans la corbeille et ${formatSize(transfers)} en transfert`,
        )}
        title={title}
      />
      <span className={detailClassName}>
        <span>
          <strong>
            {prefix}
            {formatSize(used)}
          </strong>{' '}
          {translate('of ', 'sur ')}
          {formatSize(quota)}
        </span>
        {percentage}
      </span>
      {legend}
    </>
  );
}

function StorageLegend({
  files,
  trash,
  transfers,
}: {
  files: number;
  trash: number;
  transfers: number;
}) {
  useLanguage();
  let transferLabel = null;
  if (transfers > 0)
    transferLabel = (
      <span data-kind="transfers">
        {translate('Transfers ', 'Transferts ')}
        {formatSize(transfers)}
      </span>
    );
  return (
    <span className="storage-usage-legend">
      <span data-kind="files">
        {translate('Files ', 'Fichiers ')}
        {formatSize(files)}
      </span>
      <span data-kind="trash">
        {translate('Trash ', 'Corbeille ')}
        {formatSize(trash)}
      </span>
      {transferLabel}
    </span>
  );
}
