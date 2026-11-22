import { translate, useLanguage } from './language';
import { formatSize } from './api';
import { Icon, type IconName } from './icons';
import type { UploadJob } from './uploads';

function UploadRow({ job }: { job: UploadJob }) {
  useLanguage();
  const labels = {
    waiting: translate('Waiting', 'En attente'),
    uploading: translate('Uploading', 'Envoi en cours'),
    finalizing: translate('Finalizing', 'Finalisation'),
    done: translate('Complete', 'Terminé'),
    error: translate('Failed', 'Échec'),
    cancelled: translate('Cancelled', 'Annulé'),
  };
  let icon: IconName = 'upload';
  if (job.status === 'finalizing') icon = 'refresh';
  if (job.status === 'done') icon = 'check';
  if (job.status === 'error' || job.status === 'cancelled') icon = 'close';
  let detail = `${labels[job.status]} · ${formatSize(job.file.size)}`;
  if (job.message !== '') detail = job.message;
  return (
    <li data-status={job.status}>
      <span className="transfer-icon">
        <Icon name={icon} />
      </span>
      <div>
        <strong>{job.file.name}</strong>
        <span>{detail}</span>
        <progress
          max={1}
          value={job.progress}
          aria-label={translate(`Progress for ${job.file.name}`, `Progression de ${job.file.name}`)}
        />
      </div>
      <span className="transfer-percent">{Math.round(job.progress * 100)} %</span>
    </li>
  );
}

export function TransferPanel({
  jobs,
  busy,
  onCancel,
  onDismiss,
}: {
  jobs: UploadJob[];
  busy: boolean;
  onCancel: () => void;
  onDismiss: () => void;
}) {
  useLanguage();
  if (jobs.length === 0) return null;
  const done = jobs.filter((job) => job.status === 'done').length;
  let title = translate('Transfers complete', 'Transferts terminés');
  let action = (
    <button
      className="icon-button"
      onClick={onDismiss}
      aria-label={translate('Close transfers', 'Fermer les transferts')}
    >
      <Icon name="close" />
    </button>
  );
  if (busy) {
    title = translate('Uploading files', 'Vos fichiers prennent place');
    action = <button onClick={onCancel}>{translate('Cancel', 'Annuler')}</button>;
  }
  return (
    <section className="upload-panel" aria-label={translate('Transfers', 'Transferts')}>
      <div className="card-heading">
        <div>
          <h2>{title}</h2>
          <p>
            {done}
            {translate(' of ', ' sur ')}
            {jobs.length}
            {translate(' files uploaded', ' fichiers envoyés')}
          </p>
        </div>
        {action}
      </div>
      <ul>
        {jobs.map((job) => (
          <UploadRow key={job.id} job={job} />
        ))}
      </ul>
    </section>
  );
}
