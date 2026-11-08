import { readFileSync } from 'node:fs';
import { basename, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { normalizePath } from 'vite';
import { viteStaticCopy } from 'vite-plugin-static-copy';

export function pdfAssets() {
  const root = fileURLToPath(new URL('../node_modules/pdfjs-dist/', import.meta.url));
  const { version } = JSON.parse(
    readFileSync(new URL('../node_modules/pdfjs-dist/package.json', import.meta.url), 'utf8'),
  );
  const folders = ['cmaps', 'standard_fonts', 'wasm', 'iccs', 'web/images'];
  return viteStaticCopy({
    targets: folders.map((folder) => ({
      src: normalizePath(root + folder),
      dest: `assets/pdfjs-${version}/${basename(folder)}`,
      rename: (_name, _extension, fullPath) => ({
        stripBase: true,
        name: normalizePath(relative(root + folder, fullPath)),
      }),
    })),
  });
}
