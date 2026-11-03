import { useErrorBoundary } from 'preact/hooks';
import { ServerStatus } from './server-status';
import { useServerInfo } from './use-server-info';

function Welcome() {
  const connection = useServerInfo();

  return (
    <>
      <div className="intro">
        <p className="eyebrow">Un cloud personnel, à l'essentiel</p>
        <h1>
          Vos fichiers.
          <br />
          Tout simplement.
        </h1>
        <p className="intro-description">
          Un espace pour vous et vos proches, pensé pour rester léger sur votre serveur.
        </p>
      </div>

      <ServerStatus connection={connection} />

      <section className="next-step" aria-labelledby="next-heading">
        <span className="step-number" aria-hidden="true">
          01
        </span>
        <div>
          <h2 id="next-heading">Les fondations sont posées.</h2>
          <p>
            Cette première version relie l'interface au serveur. La gestion des comptes, le stockage
            des fichiers et la compatibilité Nextcloud restent à construire.
          </p>
        </div>
      </section>
    </>
  );
}

export function App() {
  const error: unknown = useErrorBoundary()[0];
  let content = <Welcome />;

  if (error !== undefined) {
    content = (
      <section className="status-card" role="alert">
        <h1>L'interface a rencontré une erreur.</h1>
        <p>Rechargez la page pour réessayer.</p>
      </section>
    );
  }

  return (
    <div className="app-shell">
      <header className="site-header">
        <a className="brand" href="/" aria-label="LiteCloud, accueil">
          <span className="brand-mark" aria-hidden="true">
            L
          </span>
          LiteCloud
        </a>
        <span className="development-label">En développement</span>
      </header>
      <main>{content}</main>
      <footer>Un petit cloud. De la place pour l'essentiel.</footer>
    </div>
  );
}
