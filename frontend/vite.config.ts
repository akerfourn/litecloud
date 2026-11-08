import preact from '@preact/preset-vite';
import { defineConfig } from 'vitest/config';
import { pdfAssets } from './pdf-assets.mjs';

export default defineConfig({
  plugins: [preact(), ...pdfAssets()],
  server: {
    host: '127.0.0.1',
    port: 5173,
    strictPort: true,
    proxy: {
      '/api': 'http://127.0.0.1:8080',
      '/healthz': 'http://127.0.0.1:8080',
      '/status.php': 'http://127.0.0.1:8080',
      '/remote.php': 'http://127.0.0.1:8080',
      '/ocs': 'http://127.0.0.1:8080',
      '/index.php': 'http://127.0.0.1:8080',
      '/login/v2': 'http://127.0.0.1:8080',
    },
  },
  test: {
    environment: 'node',
    include: ['src/**/*.test.ts'],
  },
});
