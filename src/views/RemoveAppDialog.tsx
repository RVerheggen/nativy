import { useEffect, useState } from "react";
import { Checkbox } from "../components/controls";
import { ConfirmDialog } from "../components/overlays";
import { useStore } from "../lib/store";
import type { AppEntry } from "../lib/types";
import { errorMessage } from "../lib/types";

/** Confirmation before removing an app, with optional cleanup of its build
 *  output and its data (profile, cookies, window state). */
export function RemoveAppDialog({ app, onClose }: { app: AppEntry | null; onClose: () => void }) {
  const { deleteApp, backend } = useStore();
  const [removeOutputs, setRemoveOutputs] = useState(true);
  const [resetData, setResetData] = useState(false);
  const [paths, setPaths] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setError(null);
    setResetData(false);
    setRemoveOutputs(true);
    if (app) void backend.appDataPaths(app.id).then(setPaths).catch(() => setPaths([]));
  }, [app, backend]);

  return (
    <ConfirmDialog
      open={app !== null}
      title={`Remove ${app?.name ?? ""}?`}
      confirmLabel="Remove application"
      destructive
      busy={busy}
      onClose={onClose}
      onConfirm={async () => {
        if (!app) return;
        setBusy(true);
        setError(null);
        try {
          await deleteApp(app.id, removeOutputs, resetData);
          onClose();
        } catch (e) {
          setError(errorMessage(e));
        } finally {
          setBusy(false);
        }
      }}
    >
      <div className="stack">
        <p className="muted">
          Nativy forgets this application. Copies you already installed stay installed; remove those from your system as usual.
        </p>
        <Checkbox
          checked={removeOutputs}
          onChange={setRemoveOutputs}
          label="Delete the built installers and executable"
          description={app?.outputDir ?? "Nothing has been built yet."}
        />
        <Checkbox
          checked={resetData}
          onChange={setResetData}
          disabled={paths.length === 0}
          label="Also delete the app's data"
          description={
            paths.length ? (
              <>
                Signs you out and clears cookies, storage and window state. Removes:
                <span className="mono selectable" style={{ display: "block", marginTop: 4 }}>
                  {paths.map((p) => (
                    <span key={p} style={{ display: "block" }}>
                      {p}
                    </span>
                  ))}
                </span>
              </>
            ) : (
              "This app has no stored data."
            )
          }
        />
        {error && (
          <p className="field__message field__message--error" role="alert">
            {error}
          </p>
        )}
        <p className="small subtle">This cannot be undone.</p>
      </div>
    </ConfirmDialog>
  );
}
