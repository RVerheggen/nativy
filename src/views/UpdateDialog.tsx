import { useEffect, useState } from "react";
import { AlertCircle, Download, ExternalLink } from "lucide-react";
import { Button, Callout } from "../components/controls";
import { Dialog } from "../components/overlays";
import { Markdown } from "../components/markdown";
import { changelogUrl, changesSince, releaseUrl, type ChangelogSection } from "../lib/changelog";
import { useStore } from "../lib/store";
import { useUpdates } from "../lib/updates";

type Changes = { phase: "loading" } | { phase: "ready"; sections: ChangelogSection[] } | { phase: "error" };

function WhatsNew({ installed, available }: { installed: string; available: string }) {
  const { backend } = useStore();
  const [changes, setChanges] = useState<Changes>({ phase: "loading" });

  useEffect(() => {
    let live = true;
    setChanges({ phase: "loading" });
    backend
      .appChangelog(available)
      .then((md) => live && setChanges({ phase: "ready", sections: changesSince(md, installed, available) }))
      .catch(() => live && setChanges({ phase: "error" }));
    return () => {
      live = false;
    };
  }, [backend, installed, available]);

  const link = (url: string, label: string) => (
    <Button size="sm" variant="ghost" icon={<ExternalLink size={14} />} onClick={() => void backend.openUrl(url).catch(() => {})}>
      {label}
    </Button>
  );

  return (
    <div className="whats-new">
      {changes.phase === "loading" && (
        <div className="stack stack--sm" aria-busy="true">
          <p className="small muted">Loading what's new…</p>
          <span className="progress" aria-hidden />
        </div>
      )}
      {changes.phase === "ready" &&
        changes.sections.map((s) => (
          <section key={s.version} className="whats-new__release">
            <h3>
              Nativy {s.version}
              {s.date && <span className="whats-new__date">{s.date}</span>}
            </h3>
            <Markdown text={s.body} />
          </section>
        ))}
      {(changes.phase === "error" || (changes.phase === "ready" && changes.sections.length === 0)) && (
        <p className="small muted">The list of changes could not be loaded.</p>
      )}
      <div className="row" style={{ marginLeft: -12 }}>
        {link(changelogUrl(available), "Full changelog")}
        {link(releaseUrl(available), "Release on GitHub")}
      </div>
    </div>
  );
}

export function UpdateDialog() {
  const { snapshot } = useStore();
  const { available, dialogOpen, closeDialog, install, installNow } = useUpdates();
  if (!available) return null;

  const busy = install.phase === "download" || install.phase === "install";
  const building = snapshot.apps.find((a) => a.id === snapshot.building?.appId);
  const percent = install.phase === "download" ? install.percent : null;

  return (
    <Dialog
      open={dialogOpen}
      onClose={() => !busy && closeDialog()}
      title={`Nativy ${available.version} is available`}
      description={`You have ${available.currentVersion}. Here's what changed since then.`}
      footer={
        <>
          <div className="dialog__footer-left">
            {busy && (
              <div className="update-progress" role="status">
                <span className="small muted">
                  {install.phase === "install" ? "Installing… Nativy restarts when done." : percent !== null ? `Downloading… ${Math.round(percent)}%` : "Downloading…"}
                </span>
                <span className={`progress${percent !== null ? " progress--determinate" : ""}`} aria-hidden>
                  {percent !== null && <span style={{ width: `${percent}%` }} />}
                </span>
              </div>
            )}
          </div>
          <Button variant="ghost" onClick={closeDialog} disabled={busy}>
            Later
          </Button>
          <Button variant="primary" icon={<Download size={15} />} onClick={() => void installNow()} loading={busy} disabled={busy || Boolean(building)}>
            Update and restart
          </Button>
        </>
      }
    >
      <div className="stack">
        {building && (
          <Callout tone="warning" icon={<AlertCircle size={15} />}>
            {building.name} is building
            {snapshot.queue.length > 0 &&
              ` and ${snapshot.queue.length === 1 ? "another app waits" : `${snapshot.queue.length} apps wait`}`}
            . Updating restarts Nativy, so let the builds finish or cancel them first.
          </Callout>
        )}
        {install.phase === "error" && (
          <Callout tone="danger" icon={<AlertCircle size={15} />} title="The update did not install">
            {install.message} Nativy was not changed.
          </Callout>
        )}
        <WhatsNew installed={available.currentVersion} available={available.version} />
        <p className="small subtle">
          The update is checked against Nativy's signing key before it is installed. Your applications and settings are kept.
        </p>
      </div>
    </Dialog>
  );
}
