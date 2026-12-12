import { useEffect, useRef, useState } from "react";
import { ConfirmDialog, useToast } from "../components/overlays";
import { useStore } from "../lib/store";
import { errorMessage, type AppInput } from "../lib/types";

type Imported = { input: AppInput; file: string };

/** `.nativy` files opened from Explorer, Finder or a file manager: each opens
 *  the New application editor filled in, as Import… does. When the editor
 *  holds changes, this asks before replacing them. */
export function OpenedFileDialog() {
  const { backend, editor, openEditor, editorDirty } = useStore();
  const toast = useToast();
  const [waiting, setWaiting] = useState<Imported | null>(null);
  const editorOpen = useRef(false);
  editorOpen.current = editor !== null;

  useEffect(() => {
    let alive = true;
    const take = async () => {
      for (;;) {
        const path = await backend.takeOpenedFile().catch(() => null);
        if (!path || !alive) return;
        const file = path.split(/[\\/]/).pop() ?? path;
        try {
          const imported = { input: await backend.importAppFile(path), file };
          if (editorOpen.current && editorDirty.current) setWaiting(imported);
          else openEditor({ mode: "create", imported });
        } catch (e) {
          toast({ tone: "error", title: `Could not open ${file}`, text: errorMessage(e) });
        }
      }
    };
    void take();
    const unlisten = backend.onAppFileOpened(() => void take());
    return () => {
      alive = false;
      void unlisten.then((stop) => stop());
    };
  }, [backend]); // eslint-disable-line react-hooks/exhaustive-deps

  return (
    <ConfirmDialog
      open={waiting !== null}
      title={`Import ${waiting?.file ?? "the file"}?`}
      confirmLabel="Discard and import"
      cancelLabel="Keep editing"
      destructive
      onConfirm={() => {
        if (waiting) openEditor({ mode: "create", imported: waiting });
        setWaiting(null);
      }}
      onClose={() => setWaiting(null)}
    >
      <p>The editor has changes you haven't saved. Importing the file replaces them.</p>
    </ConfirmDialog>
  );
}
