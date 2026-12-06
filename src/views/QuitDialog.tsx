import { useEffect, useState } from "react";
import { ConfirmDialog, useToast } from "../components/overlays";
import { useStore } from "../lib/store";
import { errorMessage } from "../lib/types";

/** Asks before closing or quitting Nativy while a build runs. Rust keeps the
 *  window open and sends the request here; quitting stops the build
 *  properly before Nativy exits. */
export function QuitDialog() {
  const { snapshot, backend } = useStore();
  const toast = useToast();
  const [open, setOpen] = useState(false);
  // The app being stopped; set on confirm, so the dialog keeps saying the
  // same thing after the build leaves the snapshot.
  const [stopping, setStopping] = useState<string | null>(null);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    void backend.onQuitRequested(() => setOpen(true)).then((u) => {
      if (disposed) u();
      else unlisten = u;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [backend]);

  const buildingApp = snapshot.building ? snapshot.apps.find((a) => a.id === snapshot.building?.appId) : undefined;
  const building = stopping ?? buildingApp?.name ?? null;

  const quit = async () => {
    setStopping(buildingApp?.name ?? "");
    try {
      await backend.quitApp();
    } catch (e) {
      setStopping(null);
      setOpen(false);
      toast({ tone: "error", title: "Nativy could not quit", text: errorMessage(e) });
    }
  };

  return (
    <ConfirmDialog
      open={open}
      title={building !== null ? "A build is running. Quit and stop it?" : "Quit Nativy?"}
      confirmLabel={stopping !== null ? "Stopping the build…" : building !== null ? "Stop and quit" : "Quit"}
      cancelLabel={building !== null ? "Keep building" : "Cancel"}
      destructive={building !== null}
      busy={stopping !== null}
      onConfirm={() => void quit()}
      onClose={() => {
        if (stopping === null) setOpen(false);
      }}
    >
      {building !== null ? (
        <p>
          Quitting stops the build of <strong>{building || "this app"}</strong>. Nativy cleans up the
          unfinished build before it closes; you can build the app again later.
        </p>
      ) : (
        <p>The build has finished, so nothing is lost by quitting.</p>
      )}
    </ConfirmDialog>
  );
}
