import { Icon } from './icons';

function Crumb({
  label,
  path,
  onOpen,
}: {
  label: string;
  path: string;
  onOpen: (path: string) => void;
}) {
  function open() {
    onOpen(path);
  }
  return (
    <>
      <Icon name="chevron" />
      <button onClick={open} title={label}>
        {label}
      </button>
    </>
  );
}

export function Breadcrumbs({ path, onOpen }: { path: string; onOpen: (path: string) => void }) {
  function root() {
    onOpen('');
  }
  const segments = path.split('/').filter((part) => part !== '');
  return (
    <nav className="breadcrumbs" aria-label="Emplacement actuel">
      <button onClick={root}>
        <Icon name="files" />
        Mes fichiers
      </button>
      {segments.map((part, index) => (
        <Crumb
          key={segments.slice(0, index + 1).join('/')}
          label={part}
          path={segments.slice(0, index + 1).join('/')}
          onOpen={onOpen}
        />
      ))}
    </nav>
  );
}
