import { translate, useLanguage } from './language';
import { Icon } from './icons';
import { useFolderDrop, type FileDrag } from './use-file-move';

function Crumb({
  label,
  path,
  onOpen,
  drag,
}: {
  label: string;
  path: string;
  onOpen: (path: string) => void;
  drag: FileDrag;
}) {
  useLanguage();
  const target = useFolderDrop(path, drag);
  function open() {
    onOpen(path);
  }
  return (
    <>
      <Icon name="chevron" />
      <button onClick={open} title={label} data-drop-target={target.highlighted} {...target.events}>
        {label}
      </button>
    </>
  );
}

export function Breadcrumbs({
  path,
  onOpen,
  drag,
}: {
  path: string;
  onOpen: (path: string) => void;
  drag: FileDrag;
}) {
  useLanguage();
  const target = useFolderDrop('', drag);
  function root() {
    onOpen('');
  }
  const segments = path.split('/').filter((part) => part !== '');
  return (
    <nav className="breadcrumbs" aria-label={translate('Current location', 'Emplacement actuel')}>
      <button onClick={root} data-drop-target={target.highlighted} {...target.events}>
        <Icon name="files" />
        {translate('My files', 'Mes fichiers')}
      </button>
      {segments.map((part, index) => (
        <Crumb
          key={segments.slice(0, index + 1).join('/')}
          label={part}
          path={segments.slice(0, index + 1).join('/')}
          onOpen={onOpen}
          drag={drag}
        />
      ))}
    </nav>
  );
}
