import { useEffect, useState } from "react";
import { ConfirmDialog, useToast } from "../components/overlays";
import { useStore } from "../lib/store";
import { errorMessage } from "../lib/types";

/** Asks before closing or quitting Nativy while a build runs or apps wait
 *  to build. Rust keeps the window open and sends the request here;
 *  quitting empties the queue and stops the build properly before Nativy
 *  exits. */
export function QuitDialog() {
  const { snapshot, backend } = useStore();
  const toast = useToast();
  const [open, setOpen] = useState(false);
  // What is being stopped; set on confirm, so the dialog keeps saying the
  // same thing after the build and queue leave the snapshot.
  const [stopping, setStopping] = useState<{ name: string; waiting: number } | null>(null);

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
  const waiting = stopping?.waiting ?? snapshot.queue.length;
  // Name of the running build; "" when only queued apps wait.
  const building = stopping?.name ?? buildingApp?.name ?? (waiting > 0 ? "" : null);

  const quit = async () => {
    setStopping({ name: buildingApp?.name ?? "", waiting: snapshot.queue.length });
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
          Quitting stops the build of <strong>{building || "this app"}</strong>
          {waiting > 0 && (
            <>
              {" "}
              and cancels {waiting === 1 ? "the app" : `the ${waiting} apps`} waiting after it
            </>
          )}
          . Nativy cleans up the unfinished build before it closes; you can build again later.
        </p>
      ) : (
        <p>The build has finished, so nothing is lost by quitting.</p>
      )}
    </ConfirmDialog>
  );
}
