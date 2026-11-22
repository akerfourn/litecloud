import { translate } from './language';
import { render } from 'preact';
import { App } from './app';
import './styles.css';

const root = document.getElementById('app');
if (root === null) {
  throw new Error(
    translate(
      'The LiteCloud mount point was not found.',
      'Le point de montage de LiteCloud est introuvable.',
    ),
  );
}

render(<App />, root);
