import { CloudScene } from './cloud-scene';

export function FileWelcome() {
  return (
    <section className="welcome-card">
      <div>
        <span className="eyebrow">VOTRE PETIT COIN DE CLOUD</span>
        <h2>
          De la place pour
          <br />
          <em>tout ce qui compte.</em>
        </h2>
        <p>Vos souvenirs et vos projets, au même endroit.</p>
      </div>
      <CloudScene />
    </section>
  );
}
