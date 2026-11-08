import { describe, expect, it } from 'vitest';
import type { FileEntry } from './api';
import {
  contentUrl,
  IMAGE_PREVIEW_LIMIT,
  mediaUrl,
  previewType,
  visibleEntries,
} from './file-types';

function file(name: string, properties: Partial<FileEntry> = {}): FileEntry {
  return {
    id: 1,
    name,
    path: name,
    is_directory: false,
    size: 50,
    modified: 100,
    etag: 'fixture',
    ...properties,
  };
}

describe('local file organization', () => {
  it('searches accents and sorts numeric names without changing the server listing', () => {
    const entries = [
      file('Été 10.jpg'),
      file('été 2.jpg'),
      file('Notes.txt'),
      file('Photos', { is_directory: true }),
    ];
    expect(visibleEntries(entries, '', 'all', 'name').map((entry) => entry.name)).toEqual([
      'Photos',
      'été 2.jpg',
      'Été 10.jpg',
      'Notes.txt',
    ]);
    expect(visibleEntries(entries, ' ETE ', 'image', 'name').map((entry) => entry.name)).toEqual([
      'été 2.jpg',
      'Été 10.jpg',
    ]);
    expect(entries.map((entry) => entry.name)).toEqual([
      'Été 10.jpg',
      'été 2.jpg',
      'Notes.txt',
      'Photos',
    ]);
  });
  it('recognizes safe preview types independently from automatic download thresholds', () => {
    expect(previewType(file('photo.PNG'))).toBe('image');
    expect(previewType(file('notes.md'))).toBe('text');
    for (const name of ['page.html', 'drawing.svg', 'script.js', 'main.rs'])
      expect(previewType(file(name))).toBe('text');
    expect(previewType(file('document.pdf'))).toBe('pdf');
    expect(previewType(file('film.MP4'))).toBe('video');
    expect(previewType(file('voice.opus'))).toBe('audio');
    expect(previewType(file('archive.zip'))).toBeNull();
    expect(previewType(file('photo.png', { size: IMAGE_PREVIEW_LIMIT + 1 }))).toBe('image');
    expect(previewType(file('photo.png', { size: -1 }))).toBeNull();
    expect(previewType(file('folder.txt', { is_directory: true }))).toBeNull();
    expect(contentUrl('été/a&b.txt')).toBe('/api/v1/content?path=%C3%A9t%C3%A9%2Fa%26b.txt');
    expect(mediaUrl({ path: 'été/a&b.mp4', etag: 'abc123' })).toBe(
      '/api/v1/media?path=%C3%A9t%C3%A9%2Fa%26b.mp4&etag=abc123',
    );
  });
  it('sorts known folder sizes before pending totals, including empty folders', () => {
    const entries = [
      file('A pending', { is_directory: true, size: 0, size_status: 'pending' }),
      file('B empty', { is_directory: true, size: 0, size_status: 'ready' }),
      file('C large', { is_directory: true, size: 1024, size_status: 'stale' }),
    ];
    expect(visibleEntries(entries, '', 'all', 'size').map((entry) => entry.name)).toEqual([
      'C large',
      'B empty',
      'A pending',
    ]);
  });
});
