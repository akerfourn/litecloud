import { translate, useLanguage } from './language';
import { ShareCollection } from './share-collection';

export default function SharesPage() {
  useLanguage();
  return (
    <section className="shares-page">
      <div className="page-heading">
        <div>
          <p className="eyebrow">{translate('PUBLIC LINKS', 'Vos liens, sous contrôle')}</p>
          <h1>{translate('My shares', 'Mes partages')}</h1>
        </div>
      </div>
      <p className="muted">
        {translate(
          'Manage public file links, protection, and validity periods.',
          'Retrouvez les liens publics de vos fichiers, leur protection et leur période de validité.',
        )}
      </p>
      <ShareCollection entry={null} />
    </section>
  );
}
