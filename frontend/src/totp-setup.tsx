import { useEffect, useRef, useState } from 'preact/hooks';
import { errorMessage, formString, post } from './api';

export interface TotpSetup {
  secret: string;
  otpauth_url: string;
}

export function RecoveryCodes({ codes, onSaved }: { codes: string[]; onSaved: () => void }) {
  return (
    <div className="notice">
      <h3>Gardez une porte de secours.</h3>
      <p>
        Enregistrez ces codes dans votre gestionnaire de mots de passe ou sur papier. Ils ne seront
        plus affichés après fermeture de cet écran.
      </p>
      <ul className="mfa-codes">
        {codes.map((code) => (
          <li key={code}>
            <code>{code}</code>
          </li>
        ))}
      </ul>
      <button className="primary" onClick={onSaved}>
        J'ai enregistré mes codes
      </button>
    </div>
  );
}

export function TotpSetupForm({
  setup,
  onEnabled,
  onCancel,
}: {
  setup: TotpSetup;
  onEnabled: (codes: string[]) => void;
  onCancel: () => void;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => {
    let disposed = false;
    void import('qrcode')
      .then(async (qr) => {
        if (!disposed && canvas.current !== null)
          await qr.toCanvas(canvas.current, setup.otpauth_url, {
            width: 224,
            margin: 4,
            errorCorrectionLevel: 'M',
          });
      })
      .catch(() => {
        if (!disposed)
          setError('Le QR code ne peut pas être affiché. Vous pouvez saisir la clé manuellement.');
      });
    return () => {
      disposed = true;
    };
  }, [setup.otpauth_url]);
  function submit(event: SubmitEvent) {
    void confirm(event);
  }
  async function confirm(event: SubmitEvent) {
    event.preventDefault();
    if (!(event.currentTarget instanceof HTMLFormElement)) return;
    const form = event.currentTarget;
    setBusy(true);
    setError('');
    try {
      const result = await post<{ recovery_codes: string[] }>('/auth/totp/confirm', {
        code: formString(new FormData(form), 'code').replace(/\s/g, ''),
      });
      form.reset();
      onEnabled(result.recovery_codes);
    } catch (error: unknown) {
      setError(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }
  let errorContent = null;
  if (error !== '')
    errorContent = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  return (
    <div className="mfa-setup">
      <p>
        Scannez ce QR code avec Google Authenticator, Aegis ou votre application TOTP habituelle.
      </p>
      <canvas
        ref={canvas}
        width={224}
        height={224}
        role="img"
        aria-label="QR code de configuration du second facteur"
      />
      <details>
        <summary>Entrer la clé manuellement</summary>
        <p>Type : basé sur le temps, 6 chiffres, période de 30 secondes.</p>
        <code className="mfa-secret">{setup.secret}</code>
      </details>
      <p>
        Validez un premier code pour activer la protection. Cette configuration expire après 10
        minutes.
      </p>
      <form onSubmit={submit}>
        <label>
          Code à 6 chiffres
          <input
            name="code"
            inputMode="numeric"
            autoComplete="one-time-code"
            maxLength={8}
            required
          />
        </label>
        {errorContent}
        <div className="button-row">
          <button type="button" onClick={onCancel} disabled={busy}>
            Annuler
          </button>
          <button className="primary" type="submit" disabled={busy}>
            Confirmer et activer le 2FA
          </button>
        </div>
      </form>
    </div>
  );
}
