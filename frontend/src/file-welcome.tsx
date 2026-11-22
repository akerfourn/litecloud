import { translate, useLanguage } from './language';
import { CloudScene } from './cloud-scene';

export function FileWelcome() {
  useLanguage();
  return (
    <section className="welcome-card">
      <div>
        <span className="eyebrow">
          {translate('YOUR PERSONAL CLOUD', 'VOTRE PETIT COIN DE CLOUD')}
        </span>
        <h2>
          {translate('Room for', 'De la place pour')}
          <br />
          <em>{translate('what matters.', 'tout ce qui compte.')}</em>
        </h2>
        <p>
          {translate(
            'Keep your photos and projects together.',
            'Vos souvenirs et vos projets, au même endroit.',
          )}
        </p>
      </div>
      <CloudScene />
    </section>
  );
}
