import { expect, it } from 'vitest';
import type { FileEntry } from './api';
import {
  canAutoPreview,
  canManualPreview,
  galleryNeighbor,
  MANUAL_IMAGE_LIMIT,
} from './preview-policy';

function file(name: string, size = 10): FileEntry {
  return {
    id: name.length,
    name,
    path: name,
    size,
    is_directory: false,
    modified: 1,
    etag: 'fixture',
  };
}
const settings = {
  image_auto_bytes: 20 * 1024 * 1024,
  pdf_auto_bytes: 10 * 1024 * 1024,
  text_auto_bytes: 1024 * 1024,
};

it('waits for settings and explicit approval above each automatic threshold', () => {
  expect(canAutoPreview(file('image.jpg'), null)).toBe(false);
  for (const [name, size] of [
    ['image.jpg', settings.image_auto_bytes],
    ['document.pdf', settings.pdf_auto_bytes],
    ['main.ts', settings.text_auto_bytes],
  ] as const) {
    expect(canAutoPreview(file(name, size), settings)).toBe(true);
    expect(canAutoPreview(file(name, size + 1), settings)).toBe(false);
    expect(canManualPreview(file(name, size + 1))).toBe(true);
  }
  expect(canAutoPreview(file('image.jpg', 0), { ...settings, image_auto_bytes: 0 })).toBe(false);
  expect(canManualPreview(file('image.jpg', MANUAL_IMAGE_LIMIT + 1))).toBe(false);
  expect(canManualPreview(file('backup.zip'))).toBe(false);
});

it('navigates the supplied visible order, skips folders and stops at both ends', () => {
  const first = file('z.jpg');
  const second = file('a.pdf');
  const folder = { ...file('folder'), is_directory: true };
  const entries = [first, folder, second];
  expect(galleryNeighbor(entries, first, 1)).toBe(second);
  expect(galleryNeighbor(entries, second, -1)).toBe(first);
  expect(galleryNeighbor(entries, first, -1)).toBeNull();
  expect(galleryNeighbor(entries, second, 1)).toBeNull();
  expect(galleryNeighbor(entries, file('absent'), 1)).toBeNull();
});

it('requires explicit playback for every audio and video regardless of size or settings', () => {
  for (const name of ['film.mp4', 'song.mp3', 'recording.webm', 'voice.opus']) {
    for (const size of [100, 10 * 1024 ** 3]) {
      expect(canAutoPreview(file(name, size), settings)).toBe(false);
      expect(canAutoPreview(file(name, size), null)).toBe(false);
      expect(canManualPreview(file(name, size))).toBe(true);
    }
  }
});
