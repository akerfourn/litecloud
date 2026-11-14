import { formatSize } from './api';
import { Icon, type IconName } from './icons';
import type { UploadJob } from './uploads';

function UploadRow({ job }: { job: UploadJob }) {
  const labels = {
    waiting: 'En attente',
    uploading: 'Envoi en cours',
    finalizing: 'Finalisation',
    done: 'Terminé',
    error: 'Échec',
    cancelled: 'Annulé',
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
        <progress max={1} value={job.progress} aria-label={`Progression de ${job.file.name}`} />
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
  if (jobs.length === 0) return null;
  const done = jobs.filter((job) => job.status === 'done').length;
  let title = 'Transferts terminés';
  let action = (
    <button className="icon-button" onClick={onDismiss} aria-label="Fermer les transferts">
      <Icon name="close" />
    </button>
  );
  if (busy) {
    title = 'Vos fichiers prennent place';
    action = <button onClick={onCancel}>Annuler</button>;
  }
  return (
    <section className="upload-panel" aria-label="Transferts">
      <div className="card-heading">
        <div>
          <h2>{title}</h2>
          <p>
            {done} sur {jobs.length} fichiers envoyés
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
