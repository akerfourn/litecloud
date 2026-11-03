import type { ServerConnection } from './use-server-info';

interface ServerStatusProps {
  connection: ServerConnection;
}

export function ServerStatus({ connection }: ServerStatusProps) {
  let statusLabel = 'Connexion en cours';
  let detail = 'Vérification de la connexion avec votre serveur…';
  let statusContent = <p className="status-detail">{detail}</p>;

  if (connection.status === 'ready') {
    statusLabel = 'Connecté';
    statusContent = (
      <dl className="server-details">
        <div>
          <dt>Serveur</dt>
          <dd>{connection.info.name}</dd>
        </div>
        <div>
          <dt>Version</dt>
          <dd>{connection.info.version}</dd>
        </div>
      </dl>
    );
  } else if (connection.status === 'error') {
    statusLabel = 'Indisponible';
    detail = connection.message;
    statusContent = (
      <div className="status-detail">
        <p>{detail}</p>
        <p>Démarrez le backend, puis rechargez cette page pour réessayer.</p>
      </div>
    );
  }

  return (
    <section className="status-card" aria-labelledby="server-heading">
      <div className="card-heading">
        <h2 id="server-heading">Votre serveur</h2>
        <span className={`status-badge ${connection.status}`} role="status">
          <span className="status-dot" aria-hidden="true" />
          {statusLabel}
        </span>
      </div>
      <div aria-live="polite">{statusContent}</div>
    </section>
  );
}
