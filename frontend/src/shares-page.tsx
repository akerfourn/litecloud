import { ShareCollection } from './share-collection';

export default function SharesPage() {
  return (
    <section className="shares-page">
      <div className="page-heading">
        <div>
          <p className="eyebrow">Vos liens, sous contrôle</p>
          <h1>Mes partages</h1>
        </div>
      </div>
      <p className="muted">
        Retrouvez les liens publics de vos fichiers, leur protection et leur période de validité.
      </p>
      <ShareCollection entry={null} />
    </section>
  );
}
