import { translate } from './language';
import { useRef, useState } from 'preact/hooks';

export function useFileDrop(
  onFiles: (files: FileList) => void,
  onError: (message: string) => void,
) {
  const [dragging, setDragging] = useState(false);
  const depth = useRef(0);
  function dragOver(event: DragEvent) {
    if (event.dataTransfer?.types.includes('Files') !== true) return;
    event.preventDefault();
    if (event.dataTransfer !== null) event.dataTransfer.dropEffect = 'copy';
  }
  function dragEnter(event: DragEvent) {
    if (event.dataTransfer?.types.includes('Files') !== true) return;
    event.preventDefault();
    depth.current += 1;
    setDragging(true);
  }
  function dragLeave(event: DragEvent) {
    if (event.dataTransfer?.types.includes('Files') !== true) return;
    event.preventDefault();
    depth.current = Math.max(0, depth.current - 1);
    if (depth.current === 0) setDragging(false);
  }
  function drop(event: DragEvent) {
    if (event.dataTransfer?.types.includes('Files') !== true) return;
    event.preventDefault();
    depth.current = 0;
    setDragging(false);
    if (event.dataTransfer === null) return;
    for (const item of Array.from(event.dataTransfer.items)) {
      if (item.webkitGetAsEntry?.()?.isDirectory === true) {
        onError(
          translate(
            'To upload a folder, create it here and select the files to add.',
            'Pour ajouter un dossier, créez-le ici puis sélectionnez ses fichiers.',
          ),
        );
        return;
      }
    }
    if (event.dataTransfer.files.length > 0) onFiles(event.dataTransfer.files);
  }
  return { dragging, dragOver, dragEnter, dragLeave, drop };
}
