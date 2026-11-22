import { translate, useLanguage } from './language';
import type { RefObject } from 'preact';
import { Icon } from './icons';

interface AdminConfirmationProps {
  busy: boolean;
  inputRef: RefObject<HTMLInputElement | null>;
}

export function AdminConfirmation({ busy, inputRef }: AdminConfirmationProps) {
  useLanguage();
  return (
    <div className="admin-confirmation">
      <label>
        <span className="admin-confirmation-label">
          <Icon name="shield" />
          {translate('Confirm with 2FA', 'Confirmer avec le 2FA')}
        </span>
        <input
          ref={inputRef}
          name="admin-code"
          type="text"
          inputMode="numeric"
          autoComplete="one-time-code"
          pattern="[0-9]{6}"
          minLength={6}
          maxLength={6}
          placeholder="000000"
          required
          disabled={busy}
          aria-describedby="admin-confirmation-help"
        />
      </label>
      <p id="admin-confirmation-help" className="muted">
        {translate(
          'Enter a fresh 6-digit code from your authenticator to save this change.',
          'Saisissez un nouveau code à 6 chiffres de votre application d’authentification pour enregistrer cette modification.',
        )}
      </p>
    </div>
  );
}
