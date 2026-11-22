import { translate, useLanguage } from './language';
import { useEffect, useRef, useState } from 'preact/hooks';
import { errorMessage, formString, post } from './api';

export interface TotpSetup {
  secret: string;
  otpauth_url: string;
}

export function RecoveryCodes({ codes, onSaved }: { codes: string[]; onSaved: () => void }) {
  useLanguage();
  return (
    <div className="notice">
      <h3>{translate('Save your recovery codes', 'Gardez une porte de secours.')}</h3>
      <p>
        {translate(
          'Save these codes in your password manager or on paper. They are displayed only once.',
          'Enregistrez ces codes dans votre gestionnaire de mots de passe ou sur papier. Ils ne seront plus affichés après fermeture de cet écran.',
        )}
      </p>
      <ul className="mfa-codes">
        {codes.map((code) => (
          <li key={code}>
            <code>{code}</code>
          </li>
        ))}
      </ul>
      <button className="primary" onClick={onSaved}>
        {translate("I've saved my codes", "J'ai enregistré mes codes")}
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
  useLanguage();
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
          setError(
            translate(
              'The QR code could not be displayed. You can enter the key manually.',
              'Le QR code ne peut pas être affiché. Vous pouvez saisir la clé manuellement.',
            ),
          );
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
        {translate(
          'Scan this QR code with Google Authenticator, Aegis, or your usual TOTP app.',
          'Scannez ce QR code avec Google Authenticator, Aegis ou votre application TOTP habituelle.',
        )}
      </p>
      <canvas
        ref={canvas}
        width={224}
        height={224}
        role="img"
        aria-label={translate(
          'Two-factor setup QR code',
          'QR code de configuration du second facteur',
        )}
      />
      <details>
        <summary>{translate('Enter the key manually', 'Entrer la clé manuellement')}</summary>
        <p>
          {translate(
            'Time-based, 6 digits, 30-second period.',
            'Type : basé sur le temps, 6 chiffres, période de 30 secondes.',
          )}
        </p>
        <code className="mfa-secret">{setup.secret}</code>
      </details>
      <p>
        {translate(
          'Enter your first code to enable 2FA. Setup expires after 10 minutes.',
          'Validez un premier code pour activer la protection. Cette configuration expire après 10 minutes.',
        )}
      </p>
      <form onSubmit={submit}>
        <label>
          {translate('6-digit code', 'Code à 6 chiffres')}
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
            {translate('Cancel', 'Annuler')}
          </button>
          <button className="primary" type="submit" disabled={busy}>
            {translate('Confirm and enable 2FA', 'Confirmer et activer le 2FA')}
          </button>
        </div>
      </form>
    </div>
  );
}
