import { useEffect, useState } from 'preact/hooks';
import type { FileEntry } from './api';
import { FileCard, type FileItemProps } from './file-card';
import { FileRow } from './file-row';
import type { FileView } from './file-types';
import { Icon } from './icons';

interface ListingProps extends Omit<FileItemProps, 'entry'> {
  entries: FileEntry[];
  view: FileView;
  loading: boolean;
  hasFilter: boolean;
  hasError: boolean;
  onUpload: () => void;
}

export function FileListing({
  entries,
  view,
  loading,
  hasFilter,
  hasError,
  onUpload,
  ...actions
}: ListingProps) {
  const [limit, setLimit] = useState(100);
  useEffect(() => setLimit(100), [entries]);
  function more() {
    setLimit((value) => value + 100);
  }
  if (loading)
    return (
      <div className="empty-state" role="status">
        <span className="spinner" />
        <h2>Un instant, on ouvre le dossier…</h2>
      </div>
    );
  if (entries.length === 0) {
    let title = 'Un nouvel espace à remplir.';
    let description =
      'Vos photos, vos documents, vos idées. Déposez ici ce que vous souhaitez garder.';
    let action = (
      <button className="primary" onClick={onUpload}>
        <Icon name="upload" />
        Ajouter mes premiers fichiers
      </button>
    );
    if (hasFilter) {
      title = 'Rien par ici pour le moment.';
      description = 'Essayez un autre nom ou une autre catégorie dans ce dossier.';
      action = <></>;
    }
    if (hasError) {
      title = "Le dossier n'a pas pu être chargé.";
      description = 'Vous pouvez réessayer avec le bouton Actualiser.';
      action = <></>;
    }
    return (
      <div className="empty-state">
        <span className="empty-art">
          <Icon name="folder" />
        </span>
        <h2>{title}</h2>
        <p>{description}</p>
        {action}
      </div>
    );
  }
  const shown = entries.slice(0, limit);
  let content = (
    <div className="file-grid">
      {shown.map((entry) => (
        <FileCard key={entry.id} entry={entry} {...actions} />
      ))}
    </div>
  );
  if (view === 'list')
    content = (
      <div className="table-scroll">
        <table>
          <thead>
            <tr>
              <th>Nom</th>
              <th>Taille</th>
              <th className="file-date">Dernière modification</th>
              <th>
                <span className="sr-only">Actions</span>
              </th>
            </tr>
          </thead>
          <tbody>
            {shown.map((entry) => (
              <FileRow key={entry.id} entry={entry} {...actions} />
            ))}
          </tbody>
        </table>
      </div>
    );
  let next = null;
  if (shown.length < entries.length)
    next = (
      <button onClick={more}>
        Afficher la suite <Icon name="plus" />
      </button>
    );
  return (
    <>
      {content}
      <div className="listing-footer">
        <span>
          {shown.length} sur {entries.length} éléments
        </span>
        {next}
      </div>
    </>
  );
}
