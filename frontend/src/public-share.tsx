import { useEffect, useMemo, useRef, useState } from 'preact/hooks';
import { api, errorMessage, formString, formatSize, type FileEntry } from './api';
import { Icon } from './icons';
import { PreviewContentView } from './preview-content';
import { PreviewSettingsProvider, type PreviewSettings } from './preview-settings';
import type { PreviewSource } from './preview-source';
import './preview.css';
import './shares.css';

interface LockedShare {
  password_required: true;
}
interface OpenShare {
  password_required: false;
  id: number;
  entry: FileEntry;
  settings: PreviewSettings;
}

export default function PublicShare({ token }: { token: string | null }) {
  const [link, setLink] = useState<LockedShare | OpenShare | null>(null);
  const [loading, setLoading] = useState(token !== null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const lifecycle = useRef<AbortController | null>(null);
  const pending = useRef(false);
  useEffect(() => {
    if (token === null) return;
    const controller = new AbortController();
    lifecycle.current = controller;
    void api<LockedShare | OpenShare>('/public-shares/open', {
      method: 'POST',
      body: JSON.stringify({ token }),
      signal: controller.signal,
    })
      .then((result) => {
        if (!controller.signal.aborted) setLink(result);
      })
      .catch((reason: unknown) => {
        if (!controller.signal.aborted) setError(errorMessage(reason));
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false);
      });
    return () => controller.abort();
  }, [token]);
  function submit(event: SubmitEvent) {
    void unlock(event);
  }
  async function unlock(event: SubmitEvent) {
    event.preventDefault();
    const controller = lifecycle.current;
    if (
      pending.current ||
      token === null ||
      controller === null ||
      controller.signal.aborted ||
      !(event.currentTarget instanceof HTMLFormElement)
    )
      return;
    const form = event.currentTarget;
    const password = formString(new FormData(form), 'password');
    form.reset();
    pending.current = true;
    setBusy(true);
    setError('');
    try {
      const result = await api<LockedShare | OpenShare>('/public-shares/open', {
        method: 'POST',
        body: JSON.stringify({ token, password }),
        signal: controller.signal,
      });
      if (!controller.signal.aborted) setLink(result);
    } catch (reason: unknown) {
      if (!controller.signal.aborted) setError(errorMessage(reason));
    } finally {
      pending.current = false;
      if (!controller.signal.aborted) setBusy(false);
    }
  }
  if (link !== null && !link.password_required) return <SharedFile link={link} />;
  let content = (
    <p className="muted">Rouvrez le lien complet transmis par le propriétaire du fichier.</p>
  );
  if (loading)
    content = (
      <p role="status">
        <span className="spinner" /> Vérification du partage…
      </p>
    );
  else if (link?.password_required === true)
    content = (
      <form onSubmit={submit}>
        <p className="muted">
          Ce fichier est protégé. Saisissez le mot de passe transmis avec le partage.
        </p>
        <label>
          Mot de passe du partage
          <input
            type="password"
            name="password"
            autoComplete="off"
            maxLength={1024}
            required
            disabled={busy}
            autoFocus
          />
        </label>
        <button className="primary" disabled={busy}>
          Ouvrir le fichier
        </button>
      </form>
    );
  let feedback = null;
  if (error !== '')
    feedback = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  return (
    <section className="public-share public-share-locked card">
      <span className="dialog-emblem">
        <Icon name="share" />
      </span>
      <h1>Un fichier vous attend.</h1>
      {feedback}
      {content}
    </section>
  );
}

function SharedFile({ link }: { link: OpenShare }) {
  const source = useMemo<PreviewSource>(() => {
    const url = `/api/v1/public-shares/${link.id}/content?etag=${encodeURIComponent(link.entry.etag)}`;
    return { contentUrl: url, mediaUrl: `${url}&media=true`, public: true };
  }, [link]);
  return (
    <section className="public-share public-share-file card">
      <div className="public-share-heading">
        <div>
          <p className="eyebrow">
            <Icon name="share" /> Un fichier partagé avec vous
          </p>
          <h1>{link.entry.name}</h1>
          <p className="muted">{formatSize(link.entry.size)} · Lecture seule</p>
        </div>
        <a className="button primary" href={source.contentUrl} download={link.entry.name}>
          <Icon name="download" />
          Télécharger
        </a>
      </div>
      <PreviewSettingsProvider initial={link.settings}>
        <div className="preview-content public-share-preview">
          <PreviewContentView key={link.entry.etag} entry={link.entry} source={source} />
        </div>
      </PreviewSettingsProvider>
    </section>
  );
}
