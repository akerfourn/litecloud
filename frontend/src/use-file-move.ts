import { useLayoutEffect, useRef, useState } from 'preact/hooks';
import type { FileEntry } from './api';
import { transferError } from './file-transfer';

const FILE_DRAG_TYPE = 'application/x-litecloud-file';

export interface FileDrag {
  active: boolean;
  start: (event: DragEvent, entry: FileEntry) => void;
  end: () => void;
  accepts: (event: DragEvent) => boolean;
  canDrop: (directory: string) => boolean;
  move: (directory: string) => void;
}

export function useFileMove(
  disabled: boolean,
  onMove: (entry: FileEntry, directory: string) => void,
): FileDrag {
  const source = useRef<FileEntry | null>(null);
  const [active, setActive] = useState(false);

  function start(event: DragEvent, entry: FileEntry) {
    if (disabled || event.dataTransfer === null) {
      event.preventDefault();
      return;
    }
    source.current = entry;
    event.dataTransfer.effectAllowed = 'move';
    // Only an entry selected in this browser can become a move source.
    event.dataTransfer.setData(FILE_DRAG_TYPE, 'move');
    setActive(true);
  }
  function end() {
    source.current = null;
    setActive(false);
  }
  function accepts(event: DragEvent) {
    return source.current !== null && event.dataTransfer?.types.includes(FILE_DRAG_TYPE) === true;
  }
  function canDrop(directory: string) {
    const entry = source.current;
    return !disabled && entry !== null && transferError(entry, directory, entry.name) === '';
  }
  function move(directory: string) {
    const entry = source.current;
    if (entry !== null && canDrop(directory)) onMove(entry, directory);
    end();
  }
  return { active, start, end, accepts, canDrop, move };
}

export function useFolderDrop(directory: string, drag: FileDrag) {
  const [hovered, setHovered] = useState(false);
  useLayoutEffect(() => {
    if (!drag.active) setHovered(false);
  }, [drag.active]);
  function over(event: DragEvent) {
    if (!drag.accepts(event)) return;
    event.preventDefault();
    event.stopPropagation();
    const allowed = drag.canDrop(directory);
    if (event.dataTransfer !== null) {
      event.dataTransfer.dropEffect = 'none';
      if (allowed) event.dataTransfer.dropEffect = 'move';
    }
    setHovered(allowed);
  }
  function leave(event: DragEvent) {
    if (
      event.currentTarget instanceof Node &&
      event.relatedTarget instanceof Node &&
      event.currentTarget.contains(event.relatedTarget)
    )
      return;
    setHovered(false);
  }
  function drop(event: DragEvent) {
    setHovered(false);
    if (!drag.accepts(event)) return;
    event.preventDefault();
    event.stopPropagation();
    drag.move(directory);
  }
  return {
    highlighted: drag.active && hovered,
    events: { onDragEnter: over, onDragOver: over, onDragLeave: leave, onDrop: drop },
  };
}
