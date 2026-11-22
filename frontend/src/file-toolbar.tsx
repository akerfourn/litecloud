import { translate, useLanguage } from './language';
import type { FileEntry } from './api';
import { Breadcrumbs } from './breadcrumbs';
import { fileKind, type FileCategory, type FileSort, type FileView } from './file-types';
import { Icon, type IconName } from './icons';
import { Select, type SelectOption } from './select';
import type { FileDrag } from './use-file-move';
import { RefreshButton } from './refresh-button';

interface ToolbarProps {
  directory: string;
  query: string;
  sort: FileSort;
  view: FileView;
  loading: boolean;
  onOpen: (path: string) => void;
  onQuery: (query: string) => void;
  onSort: (sort: FileSort) => void;
  onView: (view: FileView) => void;
  onRefresh: () => void;
  drag: FileDrag;
}

export function FileToolbar({
  directory,
  query,
  sort,
  view,
  loading,
  onOpen,
  onQuery,
  onSort,
  onView,
  onRefresh,
  drag,
}: ToolbarProps) {
  useLanguage();
  const sortOptions: readonly SelectOption<FileSort>[] = [
    { value: 'name', label: translate('Name A → Z', 'Nom A → Z') },
    { value: 'modified', label: translate('Newest', 'Plus récents') },
    { value: 'size', label: translate('Largest', 'Plus volumineux') },
  ];
  function filter(event: Event) {
    if (event.currentTarget instanceof HTMLInputElement) onQuery(event.currentTarget.value);
  }
  function list() {
    onView('list');
  }
  function grid() {
    onView('grid');
  }
  return (
    <>
      <div className="folder-location">
        <Breadcrumbs path={directory} onOpen={onOpen} drag={drag} />
        <RefreshButton
          loading={loading}
          onRefresh={onRefresh}
          label={translate('Refresh folder', 'Actualiser le dossier')}
          compact
        />
      </div>
      <div className="file-toolbar">
        <label className="search-field">
          <Icon name="search" />
          <span className="sr-only">
            {translate('Search this folder', 'Rechercher dans ce dossier')}
          </span>
          <input
            type="search"
            placeholder={translate('Search this folder…', 'Rechercher dans ce dossier…')}
            value={query}
            onInput={filter}
          />
        </label>
        <div className="view-controls">
          <Select
            label={translate('Sort files', 'Trier les fichiers')}
            value={sort}
            onChange={onSort}
            options={sortOptions}
          />
          <div className="view-switch" aria-label={translate('View', 'Affichage')}>
            <button
              onClick={list}
              aria-pressed={view === 'list'}
              title={translate('List view', 'Vue liste')}
              aria-label={translate('List view', 'Vue liste')}
            >
              <Icon name="list" />
            </button>
            <button
              onClick={grid}
              aria-pressed={view === 'grid'}
              title={translate('Grid view', 'Vue grille')}
              aria-label={translate('Grid view', 'Vue grille')}
            >
              <Icon name="grid" />
            </button>
          </div>
        </div>
      </div>
    </>
  );
}

interface CategoryProps {
  value: FileCategory;
  selected: FileCategory;
  label: string;
  icon: IconName;
  count: number;
  onSelect: (value: FileCategory) => void;
}

function Category({ value, selected, label, icon, count, onSelect }: CategoryProps) {
  useLanguage();
  let countLabel = translate(`${count} items`, `${count} éléments`);
  if (count === 1) countLabel = translate('1 item', '1 élément');
  function select() {
    onSelect(value);
  }
  return (
    <button
      className="category-card"
      data-kind={value}
      aria-pressed={selected === value}
      onClick={select}
    >
      <span className="category-icon">
        <Icon name={icon} />
      </span>
      <span>
        <strong>{label}</strong>
        <span>{countLabel}</span>
      </span>
      <Icon name="arrow" className="category-arrow" />
    </button>
  );
}

export function FileCategories({
  entries,
  selected,
  onSelect,
}: {
  entries: FileEntry[];
  selected: FileCategory;
  onSelect: (value: FileCategory) => void;
}) {
  useLanguage();
  const counts = { all: entries.length, image: 0, document: 0, video: 0 };
  for (const entry of entries) {
    const kind = fileKind(entry);
    if (kind === 'image' || kind === 'document' || kind === 'video') counts[kind] += 1;
  }
  return (
    <div
      className="category-grid"
      aria-label={translate('Filter files by type', 'Filtrer les fichiers par type')}
    >
      <Category
        value="all"
        selected={selected}
        label={translate('All', 'Tout')}
        icon="files"
        count={counts.all}
        onSelect={onSelect}
      />
      <Category
        value="image"
        selected={selected}
        label="Images"
        icon="image"
        count={counts.image}
        onSelect={onSelect}
      />
      <Category
        value="document"
        selected={selected}
        label="Documents"
        icon="document"
        count={counts.document}
        onSelect={onSelect}
      />
      <Category
        value="video"
        selected={selected}
        label={translate('Videos', 'Vidéos')}
        icon="video"
        count={counts.video}
        onSelect={onSelect}
      />
    </div>
  );
}
