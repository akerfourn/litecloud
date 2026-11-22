import { translate, useLanguage } from './language';
import { useEffect, useState } from 'preact/hooks';
import { textLanguage } from './text-languages';
import type { HighlightToken } from './text-highlight';
import type { HighlightResult } from './text-highlight.worker';
import { Icon } from './icons';
import { textPage, TEXT_PAGE_CHARACTERS } from './text-pages';

function Tokens({ tokens }: { tokens: HighlightToken[] }) {
  useLanguage();
  return (
    <>
      {tokens.map((token, index) => {
        if (token.text !== null) return token.text;
        return (
          <span key={index} className={token.classes}>
            <Tokens tokens={token.children} />
          </span>
        );
      })}
    </>
  );
}

export default function TextPreview({ name, text }: { name: string; text: string }) {
  useLanguage();
  const [page, setPage] = useState(0);
  const [tokens, setTokens] = useState<HighlightToken[] | null>(null);
  const [notice, setNotice] = useState('');
  const language = textLanguage(name) ?? 'plaintext';
  const count = Math.max(1, Math.ceil(text.length / TEXT_PAGE_CHARACTERS));
  const part = textPage(text, page);
  useEffect(() => {
    setTokens(null);
    setNotice('');
    if (language === 'plaintext') return;
    const worker = new Worker(new URL('./text-highlight.worker.ts', import.meta.url), {
      type: 'module',
    });
    const timeout = setTimeout(() => {
      worker.terminate();
      setNotice(
        translate(
          'Highlighting stopped. The text is still available.',
          'Coloration interrompue ; le texte reste disponible.',
        ),
      );
    }, 5000);
    worker.onmessage = (event: MessageEvent<HighlightResult>) => {
      clearTimeout(timeout);
      setTokens(event.data.tokens);
      if (event.data.tokens === null)
        setNotice(
          translate(
            'Showing plain text for this language.',
            'Affichage en texte simple pour ce langage.',
          ),
        );
      worker.terminate();
    };
    worker.onerror = () => {
      clearTimeout(timeout);
      worker.terminate();
      setNotice(
        translate(
          'Highlighting unavailable. Showing plain text.',
          'Coloration indisponible ; affichage en texte simple.',
        ),
      );
    };
    worker.postMessage({ text: part, language });
    return () => {
      clearTimeout(timeout);
      worker.terminate();
    };
  }, [part, language]);
  function previous() {
    setPage((page) => Math.max(0, page - 1));
  }
  function next() {
    setPage((page) => Math.min(count - 1, page + 1));
  }
  let content = <>{part}</>;
  if (tokens !== null) content = <Tokens tokens={tokens} />;
  let paging = null;
  if (count > 1)
    paging = (
      <div className="button-row">
        <button
          onClick={previous}
          disabled={page === 0}
          aria-label={translate('Previous text section', 'Partie précédente du texte')}
        >
          <Icon name="chevron-left" />
        </button>
        <span>
          {translate('Section ', 'Partie ')}
          {page + 1} / {count}
        </span>
        <button
          onClick={next}
          disabled={page + 1 >= count}
          aria-label={translate('Next text section', 'Partie suivante du texte')}
        >
          <Icon name="chevron" />
        </button>
      </div>
    );
  let feedback = null;
  if (notice !== '') feedback = <span role="status">{notice}</span>;
  return (
    <section
      className="text-preview"
      aria-label={translate('Read-only file contents', 'Contenu du fichier en lecture seule')}
    >
      <div className="text-toolbar">
        <span>
          {language}
          {translate(' · Read-only', ' · Lecture seule')}
        </span>
        {paging}
        {feedback}
      </div>
      <pre className="preview-text" tabIndex={0}>
        <code>{content}</code>
      </pre>
    </section>
  );
}
