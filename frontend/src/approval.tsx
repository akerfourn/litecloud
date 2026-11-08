import { useEffect, useState } from 'preact/hooks';
import { errorMessage, post } from './api';

export function Approval({
  flow,
  username,
  onCancel,
}: {
  flow: string;
  username: string;
  onCancel: () => void;
}) {
  const [clientName, setClientName] = useState('Client Nextcloud');
  const [approved, setApproved] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => {
    let disposed = false;
    void post<{ name: string }>('/auth/flow-info', { flow })
      .then((client) => {
        if (!disposed) setClientName(client.name);
      })
      .catch((error: unknown) => {
        if (!disposed) setError(errorMessage(error));
      });
    return () => {
      disposed = true;
    };
  }, [flow]);
  async function approve() {
    setBusy(true);
    setError('');
    try {
      await post('/auth/approve', { flow });
      setApproved(true);
    } catch (error: unknown) {
      setError(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }
  function handleApprove() {
    void approve();
  }
  let errorContent = null;
  if (error !== '')
    errorContent = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  if (approved)
    return (
      <section className="login-card">
        <h1>Connexion autorisée.</h1>
        <p>Retournez dans votre application Nextcloud pour retrouver vos fichiers.</p>
        <button onClick={onCancel}>Ouvrir mes fichiers</button>
      </section>
    );
  return (
    <section className="login-card">
      <p className="eyebrow">Nouvel appareil</p>
      <h1>Connecter votre application Nextcloud ?</h1>
      <p className="notice">
        Appareil annoncé : {clientName}
        <br />
        Compte : <strong>{username}</strong>
      </p>
      <p>
        Ce client pourra consulter et modifier vos fichiers. Vous pourrez révoquer son accès dans
        Mon profil → Sécurité et accès.
      </p>
      <p>
        Autorisez cette demande uniquement si vous venez de lancer la connexion depuis votre
        application.
      </p>
      {errorContent}
      <div className="button-row">
        <button onClick={onCancel} disabled={busy}>
          Refuser
        </button>
        <button className="primary" onClick={handleApprove} disabled={busy}>
          Autoriser l'accès
        </button>
      </div>
    </section>
  );
}
