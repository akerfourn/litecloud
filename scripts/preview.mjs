import { fileURLToPath } from 'node:url';

// This entry point configures only its own process and the Cargo child.
process.env.LITECLOUD_WEB_DIR ??= fileURLToPath(new URL('../frontend/dist', import.meta.url));
await import('./cargo.mjs');
