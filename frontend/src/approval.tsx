import { translate, useLanguage } from './language';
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
  useLanguage();
  const [clientName, setClientName] = useState(translate('Nextcloud client', 'Client Nextcloud'));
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
        <h1>{translate('Connection approved.', 'Connexion autorisée.')}</h1>
        <p>
          {translate(
            'Return to the Nextcloud app to access your files.',
            'Retournez dans votre application Nextcloud pour retrouver vos fichiers.',
          )}
        </p>
        <button onClick={onCancel}>{translate('Open my files', 'Ouvrir mes fichiers')}</button>
      </section>
    );
  return (
    <section className="login-card">
      <p className="eyebrow">{translate('New device', 'Nouvel appareil')}</p>
      <h1>{translate('Connect your Nextcloud app?', 'Connecter votre application Nextcloud ?')}</h1>
      <p className="notice">
        {translate('Device: ', 'Appareil annoncé : ')}
        {clientName}
        <br />
        {translate('Account: ', 'Compte : ')}
        <strong>{username}</strong>
      </p>
      <p>
        {translate(
          'This client can read and modify your files. You can revoke access under My profile → Security and access.',
          'Ce client pourra consulter et modifier vos fichiers. Vous pourrez révoquer son accès dans Mon profil → Sécurité et accès.',
        )}
      </p>
      <p>
        {translate(
          'Approve only if you started this connection from your Nextcloud app.',
          'Autorisez cette demande uniquement si vous venez de lancer la connexion depuis votre application.',
        )}
      </p>
      {errorContent}
      <div className="button-row">
        <button onClick={onCancel} disabled={busy}>
          {translate('Deny', 'Refuser')}
        </button>
        <button className="primary" onClick={handleApprove} disabled={busy}>
          {translate('Approve access', "Autoriser l'accès")}
        </button>
      </div>
    </section>
  );
}
