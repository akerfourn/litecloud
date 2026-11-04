import type { FileEntry } from './api';
import { Breadcrumbs } from './breadcrumbs';
import { fileKind, type FileCategory, type FileSort, type FileView } from './file-types';
import { Icon, type IconName } from './icons';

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
}: ToolbarProps) {
  function filter(event: Event) {
    if (event.currentTarget instanceof HTMLInputElement) onQuery(event.currentTarget.value);
  }
  function order(event: Event) {
    if (!(event.currentTarget instanceof HTMLSelectElement)) return;
    const value = event.currentTarget.value;
    if (value === 'name' || value === 'size' || value === 'modified') onSort(value);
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
        <Breadcrumbs path={directory} onOpen={onOpen} />
        <button
          className="icon-button"
          onClick={onRefresh}
          disabled={loading}
          title="Actualiser le dossier"
          aria-label="Actualiser le dossier"
        >
          <Icon name="refresh" />
        </button>
      </div>
      <div className="file-toolbar">
        <label className="search-field">
          <Icon name="search" />
          <span className="sr-only">Rechercher dans ce dossier</span>
          <input
            type="search"
            placeholder="Rechercher dans ce dossier…"
            value={query}
            onInput={filter}
          />
        </label>
        <div className="view-controls">
          <select aria-label="Trier les fichiers" value={sort} onChange={order}>
            <option value="name">Nom A → Z</option>
            <option value="modified">Plus récents</option>
            <option value="size">Plus volumineux</option>
          </select>
          <div className="view-switch" aria-label="Affichage">
            <button
              onClick={list}
              aria-pressed={view === 'list'}
              title="Vue liste"
              aria-label="Vue liste"
            >
              <Icon name="list" />
            </button>
            <button
              onClick={grid}
              aria-pressed={view === 'grid'}
              title="Vue grille"
              aria-label="Vue grille"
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
  let countLabel = `${count} éléments`;
  if (count === 1) countLabel = '1 élément';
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
  const counts = { all: entries.length, image: 0, document: 0, video: 0 };
  for (const entry of entries) {
    const kind = fileKind(entry);
    if (kind === 'image' || kind === 'document' || kind === 'video') counts[kind] += 1;
  }
  return (
    <div className="category-grid" aria-label="Filtrer les fichiers par type">
      <Category
        value="all"
        selected={selected}
        label="Tout"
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
        label="Vidéos"
        icon="video"
        count={counts.video}
        onSelect={onSelect}
      />
    </div>
  );
}
