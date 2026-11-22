import { translate, useLanguage } from './language';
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
  useLanguage();
  const [limit, setLimit] = useState(100);
  useEffect(() => setLimit(100), [entries]);
  function more() {
    setLimit((value) => value + 100);
  }
  if (loading)
    return (
      <div className="empty-state" role="status">
        <span className="spinner" />
        <h2>{translate('Opening folder…', 'Un instant, on ouvre le dossier…')}</h2>
      </div>
    );
  if (entries.length === 0) {
    let title = translate('This folder is empty.', 'Un nouvel espace à remplir.');
    let description = translate(
      'Drag files here to upload them.',
      'Vos photos, vos documents, vos idées. Déposez ici ce que vous souhaitez garder.',
    );
    let action = (
      <button className="primary" onClick={onUpload}>
        <Icon name="upload" />
        {translate('Add files', 'Ajouter mes premiers fichiers')}
      </button>
    );
    if (hasFilter) {
      title = translate('No matching files.', 'Rien par ici pour le moment.');
      description = translate(
        'Try another name or category in this folder.',
        'Essayez un autre nom ou une autre catégorie dans ce dossier.',
      );
      action = <></>;
    }
    if (hasError) {
      title = translate('The folder could not be loaded.', "Le dossier n'a pas pu être chargé.");
      description = translate(
        'Use Refresh to try again.',
        'Vous pouvez réessayer avec le bouton Actualiser.',
      );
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
              <th>{translate('Name', 'Nom')}</th>
              <th>{translate('Size', 'Taille')}</th>
              <th className="file-date">{translate('Last modified', 'Dernière modification')}</th>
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
        {translate('Show more ', 'Afficher la suite ')}
        <Icon name="plus" />
      </button>
    );
  return (
    <>
      {content}
      <div className="listing-footer">
        <span>
          {shown.length}
          {translate(' of ', ' sur ')}
          {entries.length}
          {translate(' items', ' éléments')}
        </span>
        {next}
      </div>
    </>
  );
}
