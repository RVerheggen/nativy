import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import {
  AlertTriangle,
  ArrowLeft,
  ArrowRightLeft,
  ChevronDown,
  ChevronRight,
  CircleCheck,
  CircleX,
  Copy,
  Eraser,
  FileText,
  FolderOpen,
  Hammer,
  ListX,
  MoreHorizontal,
  Pencil,
  Play,
  ShieldAlert,
  Square,
  Trash2,
} from "lucide-react";
import { AppIcon, StatusBadge } from "../components/app";
import { Badge, Button, Callout, Card, IconButton } from "../components/controls";
import { ConfirmDialog, DropdownMenu, useToast } from "../components/overlays";
import { useStore } from "../lib/store";
import { buildSteps, type BuildStep } from "../lib/buildSteps";
import { displayUrl, formatBytes, formatDuration, formatRelative } from "../lib/format";
import { DEFAULT_OPTIONS, canMoveToRuntime, errorMessage, madeFromRuntime, type AppEntry, type AppProblems, type OldCopy, type OS } from "../lib/types";
import { OPTIONS, PLATFORM_LABEL, platformBadge } from "../lib/options";
import { RemoveAppDialog } from "./RemoveAppDialog";

function useElapsed(since: number | null) {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    if (since === null) return;
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, [since]);
  return since === null ? 0 : now - since;
}

/** Options that differ from the defaults, for the summary card. */
function changedOptions(app: AppEntry, os: OS) {
  return OPTIONS.filter((def) => JSON.stringify(app.options[def.key]) !== JSON.stringify(DEFAULT_OPTIONS[def.key])).map((def) => {
    const value = app.options[def.key];
    const text =
      typeof value === "boolean"
        ? value
          ? "On"
          : "Off"
        : value === null
          ? "Default"
          : Array.isArray(value)
            ? `${value.length} file${value.length === 1 ? "" : "s"}`
            : String(value);
    const inactive = def.platforms && !def.platforms.includes(os);
    return { def, text, inactive, risky: Boolean(def.risk && value === true) };
  });
}

export function AppDetailsView({ id }: { id: string }) {
  const { snapshot, navigate, openEditor, buildApp, cancelBuild, launchApp, revealApp, liveLogs, backend } = useStore();
  const toast = useToast();
  const app = snapshot.apps.find((a) => a.id === id);
  const os = snapshot.platform.os;
  const [storedLog, setStoredLog] = useState("");
  const [removing, setRemoving] = useState(false);
  const [resetOpen, setResetOpen] = useState(false);
  const [resetPaths, setResetPaths] = useState<string[]>([]);
  const [resetting, setResetting] = useState(false);
  const [cancelling, setCancelling] = useState(false);
  const [problems, setProblems] = useState<AppProblems>({ error: null, warnings: [] });
  const [oldCopies, setOldCopies] = useState<OldCopy[]>([]);
  const [removingCopy, setRemovingCopy] = useState<OldCopy | null>(null);
  const [removingBusy, setRemovingBusy] = useState(false);
  const [showLog, setShowLog] = useState(false);
  const logRef = useRef<HTMLPreElement>(null);
  const stickToBottom = useRef(true);

  const building = snapshot.building?.appId === id;
  const otherBuilding = snapshot.building !== null && !building;
  const runningApp = otherBuilding ? snapshot.apps.find((a) => a.id === snapshot.building?.appId) : undefined;
  // Place in the build queue, from 1; 0 when not waiting.
  const queuePosition = building ? 0 : snapshot.queue.indexOf(id) + 1;
  const queued = queuePosition > 0;
  const elapsed = useElapsed(building ? (snapshot.building?.startedAt ?? Date.now()) : null);

  // Stored log: on open, and again when a build finishes.
  useEffect(() => {
    if (!app || building) return;
    void backend.readBuildLog(app.id).then(setStoredLog).catch(() => setStoredLog(""));
    setCancelling(false);
  }, [app?.id, app?.lastBuild?.finishedAt, building, backend]); // eslint-disable-line react-hooks/exhaustive-deps

  // Problems from the app's last start (apps made from the runtime): on
  // open, after a build, and when Nativy comes back to the front, since the
  // app may have been started in the meantime.
  useEffect(() => {
    if (!app || building) return;
    const load = () => {
      void backend.appProblems(app.id).then(setProblems).catch(() => {});
      void backend.oldCopies(app.id).then(setOldCopies).catch(() => {});
    };
    load();
    window.addEventListener("focus", load);
    return () => window.removeEventListener("focus", load);
  }, [app?.id, app?.lastBuild?.finishedAt, building, backend]); // eslint-disable-line react-hooks/exhaustive-deps

  const live = liveLogs[id];
  const logText = building ? (live ?? []).join("\n") : storedLog;

  useEffect(() => {
    const el = logRef.current;
    if (el && stickToBottom.current) el.scrollTop = el.scrollHeight;
  }, [logText]);

  const changed = useMemo(() => (app ? changedOptions(app, os) : []), [app, os]);

  if (!app) {
    return (
      <div className="page">
        <button type="button" className="back-link" onClick={() => navigate({ name: "apps" })}>
          <ArrowLeft size={14} aria-hidden /> Applications
        </button>
        <p className="muted">This application no longer exists.</p>
      </div>
    );
  }

  const built = app.artifacts.length > 0;
  const iconSrc = app.icon ? backend.iconUrl(app.icon) || null : null;
  const last = app.lastBuild;
  // Made from the runtime: a short list of steps, the log behind a toggle.
  const runtimeBuild = building || queued || !last ? madeFromRuntime(app, os, snapshot.settings) : !!last.runtime;
  const steps = runtimeBuild ? buildSteps(logText) : [];
  const logShown = !runtimeBuild || showLog;
  // What Nativy launches: the executable, or a macOS app bundle.
  const binary = app.artifacts.find((a) => a.format === "binary" || a.format === "app");

  const openReset = async () => {
    setResetPaths(await backend.appDataPaths(app.id).catch(() => []));
    setResetOpen(true);
  };

  return (
    <div className="page">
      <button type="button" className="back-link" onClick={() => navigate({ name: "apps" })}>
        <ArrowLeft size={14} aria-hidden /> Applications
      </button>

      <header className="detail-header">
        <AppIcon app={app} src={iconSrc} size="xl" />
        <div className="detail-header__text">
          <h1 className="truncate">{app.name}</h1>
          <p className="detail-header__meta">
            <span className="truncate selectable">{displayUrl(app)}</span>
            <StatusBadge status={app.status} queued={queued} />
          </p>
        </div>
        <div className="page-header__actions">
          {built && (
            <Button variant="primary" icon={<Play size={16} />} onClick={() => void launchApp(app.id).catch(() => {})}>
              Launch
            </Button>
          )}
          {building ? (
            <Button
              icon={<Square size={14} />}
              loading={cancelling}
              onClick={() => {
                setCancelling(true);
                void cancelBuild(app.id).catch(() => setCancelling(false));
              }}
            >
              Cancel build
            </Button>
          ) : queued ? (
            <Button icon={<ListX size={16} />} onClick={() => void cancelBuild(app.id).catch(() => {})}>
              Remove from queue
            </Button>
          ) : (
            <Button
              variant={built ? "secondary" : "primary"}
              icon={<Hammer size={16} />}
              title={runningApp ? `${runningApp.name} is building; this build waits until it is done.` : undefined}
              onClick={() => {
                stickToBottom.current = true;
                void buildApp(app.id).catch(() => {});
              }}
            >
              {built ? "Rebuild" : "Build"}
            </Button>
          )}
          <IconButton label="Edit" bordered onClick={() => openEditor({ mode: "edit", id: app.id })} disabled={building}>
            <Pencil size={16} />
          </IconButton>
          <DropdownMenu
            items={[
              { label: "Show build output", icon: <FolderOpen size={15} />, onSelect: () => void revealApp(app.id).catch(() => {}), disabled: !built },
              { label: "Reset app data…", icon: <Eraser size={15} />, onSelect: () => void openReset() },
              { label: "Remove…", icon: <Trash2 size={15} />, onSelect: () => setRemoving(true), danger: true, separatorBefore: true, disabled: building },
            ]}
            trigger={(props) => (
              <IconButton label="More actions" bordered tooltip={false} {...props}>
                <MoreHorizontal size={16} />
              </IconButton>
            )}
          />
        </div>
      </header>

      <div className="detail-grid">
        <div className="stack">
          {canMoveToRuntime(app, os, snapshot.settings) && !building && !queued && (
            <Callout icon={<ArrowRightLeft size={16} />} title="Built with pake-cli">
              <p>
                Moving makes {app.name} again from Nativy's runtime, in a moment and without build tools. Its sign-ins and settings come along.
                Close the app first.
              </p>
              <div style={{ marginTop: 8 }}>
                <Button
                  size="sm"
                  variant="primary"
                  icon={<ArrowRightLeft size={14} />}
                  onClick={() => {
                    stickToBottom.current = true;
                    void buildApp(app.id).catch(() => {});
                  }}
                >
                  Move to the new runtime
                </Button>
              </div>
            </Callout>
          )}
          {app.status === "outdated" && !building && (
            <Callout tone="warning" icon={<AlertTriangle size={16} />} title="Settings changed since the last build">
              Rebuild to apply them. Launch still opens the previous build.
            </Callout>
          )}
          {last?.error && !building && !queued && app.status === "failed" && (
            <Callout tone="danger" icon={<AlertTriangle size={16} />} title={last.error.message}>
              {last.error.hint ?? "See the build log below."} <span className="mono subtle">({last.error.code})</span>
            </Callout>
          )}

          <Card
            bodyless
            title="Build"
            actions={
              <span className="row small muted">
                {building ? (
                  <span aria-live="off">Running for {formatDuration(elapsed)}</span>
                ) : queued ? (
                  <span>
                    {queuePosition > 1
                      ? `Queued, number ${queuePosition} in line`
                      : runningApp
                        ? `Queued, next after ${runningApp.name}`
                        : "Starting…"}
                  </span>
                ) : last?.finishedAt ? (
                  <span>
                    {last.cancelled ? "Cancelled" : last.ok ? "Finished" : "Failed"} {formatRelative(last.finishedAt)} ·{" "}
                    {formatDuration(last.finishedAt - last.startedAt)}
                  </span>
                ) : (
                  <span>Never built</span>
                )}
                {logText && (
                  <IconButton
                    label="Copy log"
                    size="sm"
                    onClick={() =>
                      void navigator.clipboard
                        .writeText(logText)
                        .then(() => toast({ tone: "info", title: "Build log copied" }))
                        .catch(() => {})
                    }
                  >
                    <Copy size={14} />
                  </IconButton>
                )}
              </span>
            }
          >
            {building && (
              <div className="card__body stack stack--sm">
                <div className="progress" role="progressbar" aria-label={`Building ${app.name}`} />
                <p className="small muted">
                  {runtimeBuild
                    ? "Making the app from Nativy's runtime."
                    : "The first build downloads pake-cli and the Rust toolchain and can take several minutes. Later builds reuse the cache."}
                </p>
                {steps.length > 0 && <StepList steps={steps} />}
              </div>
            )}
            {!building && steps.length > 0 && (
              <div className="card__body">
                <StepList steps={steps} />
              </div>
            )}
            {runtimeBuild && logText && (
              <button
                type="button"
                className="log-toggle"
                aria-expanded={showLog}
                onClick={() => {
                  stickToBottom.current = true;
                  setShowLog((v) => !v);
                }}
              >
                {showLog ? <ChevronDown size={14} aria-hidden /> : <ChevronRight size={14} aria-hidden />}
                {showLog ? "Hide full log" : "Show full log"}
              </button>
            )}
            {!building && !last && (
              <div className="card__body">
                <p className="small muted">
                  {madeFromRuntime(app, snapshot.platform.os, snapshot.settings) ? (
                    <>Building makes a native app from this website in a moment, from Nativy's runtime. No build tools are needed.</>
                  ) : (
                    <>
                      Building turns this website into a native app with pake-cli {snapshot.pakeVersion}. Check the build tools under pake-cli in Settings first
                      if this is your first build.
                    </>
                  )}
                </p>
              </div>
            )}
            {logShown && <pre
              ref={logRef}
              className="log"
              tabIndex={0}
              aria-label="Build log"
              onScroll={(e) => {
                const el = e.currentTarget;
                stickToBottom.current = el.scrollHeight - el.scrollTop - el.clientHeight < 24;
              }}
            >
              {logText}
            </pre>}
          </Card>

          {built && (
            <Card title="Outputs" actions={<Button size="sm" variant="ghost" icon={<FolderOpen size={14} />} onClick={() => void revealApp(app.id).catch(() => {})}>Show in folder</Button>}>
              <div>
                {app.artifacts.map((a) => (
                  <div className="artifact" key={a.path}>
                    <FileText size={15} className="subtle" aria-hidden />
                    <span className="grow truncate mono selectable" title={a.path}>
                      {a.path.split(/[\\/]/).pop()}
                    </span>
                    <Badge>{a.format === "binary" ? "executable" : a.format}</Badge>
                    <span className="subtle" style={{ fontVariantNumeric: "tabular-nums" }}>
                      {formatBytes(a.sizeBytes)}
                    </span>
                  </div>
                ))}
              </div>
              {!binary && <p className="small muted" style={{ marginTop: 8 }}>No executable was kept, so Nativy cannot launch this build. Rebuild it.</p>}
              {(os === "windows" || os === "macos") && !last?.runtime && (
                <p className="small subtle" style={{ marginTop: 8 }}>
                  Builds are unsigned: {os === "windows" ? "SmartScreen" : "Gatekeeper"} warns the first time the installer or app is opened.
                </p>
              )}
            </Card>
          )}
          {(problems.error || problems.warnings.length > 0) && (
            <Card title={problems.error ? "The app could not start" : "Problems at the app's last start"}>
              <div className="stack stack--sm small">
                {problems.error && <p className="selectable">{problems.error}</p>}
                {problems.warnings.length > 0 && (
                  <ul style={{ margin: 0, paddingLeft: 18 }}>
                    {problems.warnings.map((w, i) => (
                      <li key={i} className="selectable">
                        {w}
                      </li>
                    ))}
                  </ul>
                )}
                <p className="muted">
                  {problems.error ? "Build the app again to repair it." : "Change the setting it names and build the app again."}
                </p>
              </div>
            </Card>
          )}
          {oldCopies.length > 0 && (
            <Card title={oldCopies.length === 1 ? "An older copy is still installed" : "Older copies are still installed"}>
              <div className="stack stack--sm small">
                <p className="muted">
                  {app.name} was installed earlier from a pake-cli build. Nativy's own copy replaces it, so the older one can go.
                </p>
                {oldCopies.map((copy) => (
                  <div key={copy.id} className="stack stack--sm">
                    <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                      <div style={{ minWidth: 0, flex: 1 }}>
                        <div className="truncate">{copy.name}</div>
                        <div className="mono subtle truncate selectable">{copy.location}</div>
                      </div>
                      {!copy.command && (
                        <Button size="sm" variant="danger-ghost" icon={<Trash2 size={14} />} onClick={() => setRemovingCopy(copy)}>
                          Remove…
                        </Button>
                      )}
                    </div>
                    {copy.command && (
                      <>
                        <p className="muted">Run this in a terminal to remove it. It asks for your password.</p>
                        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                          <code className="mono selectable" style={{ flex: 1 }}>
                            {copy.command}
                          </code>
                          <IconButton
                            label="Copy command"
                            size="sm"
                            onClick={() =>
                              void navigator.clipboard
                                .writeText(copy.command ?? "")
                                .then(() => toast({ tone: "info", title: "Command copied" }))
                                .catch(() => {})
                            }
                          >
                            <Copy size={14} />
                          </IconButton>
                        </div>
                      </>
                    )}
                  </div>
                ))}
              </div>
            </Card>
          )}
          {last && last.warnings.length > 0 && (
            <Card title="Warnings from pake-cli">
              <ul className="small" style={{ margin: 0, paddingLeft: 18 }}>
                {last.warnings.map((w, i) => (
                  <li key={i} className="selectable">
                    {w}
                  </li>
                ))}
              </ul>
            </Card>
          )}
        </div>

        <div className="stack">
          <Card title="Details">
            <dl className="kv">
              <dt>Source</dt>
              <dd className="selectable">{app.source === "web" ? app.url : app.url}</dd>
              <dt>Version</dt>
              <dd>{app.options.appVersion}</dd>
              <dt>Identifier</dt>
              <dd className="mono selectable">{app.identifier}</dd>
              <dt>Builds for</dt>
              <dd>
                {PLATFORM_LABEL[os]} ({snapshot.platform.arch})
              </dd>
              <dt>Created</dt>
              <dd>{formatRelative(app.createdAt)}</dd>
              <dt>Changed</dt>
              <dd>{formatRelative(app.updatedAt)}</dd>
            </dl>
          </Card>

          <Card title="Customized">
            {changed.length === 0 && !app.customCss && !app.customJs ? (
              <p className="small muted">Default settings.</p>
            ) : (
              <dl className="kv">
                {changed.map(({ def, text, inactive, risky }) => (
                  <FragmentRow key={def.key} label={def.label}>
                    <span className="row row--wrap" style={{ gap: 4 }}>
                      <span className="truncate">{text}</span>
                      {risky && (
                        <Badge tone="warning" icon={<ShieldAlert size={11} aria-hidden />}>
                          Risk
                        </Badge>
                      )}
                      {inactive && <Badge>{platformBadge(def.platforms)}: no effect here</Badge>}
                    </span>
                  </FragmentRow>
                ))}
                {app.customCss && <FragmentRow label="Custom CSS">{app.customCss.split("\n").length} lines</FragmentRow>}
                {app.customJs && (
                  <FragmentRow label="Custom JavaScript">
                    <span className="row" style={{ gap: 4 }}>
                      {app.customJs.split("\n").length} lines
                      {app.customJs.includes("__TAURI__") && (
                        <Badge tone="warning" icon={<ShieldAlert size={11} aria-hidden />}>
                          Native bridge
                        </Badge>
                      )}
                    </span>
                  </FragmentRow>
                )}
              </dl>
            )}
          </Card>

          <Card title={`On ${PLATFORM_LABEL[os]}`}>
            <ul className="small muted" style={{ margin: 0, paddingLeft: 18, display: "grid", gap: 6 }}>
              {os === "windows" && (
                <>
                  <li>Keyboard shortcuts live in the page and stop working after navigating to another site.</li>
                  <li>No taskbar badge for unread counts.</li>
                </>
              )}
              {os === "linux" && (
                <>
                  <li>The tray icon has a menu but no click action.</li>
                  <li>Sign-in popups open in the same window.</li>
                  <li>Global shortcuts are unreliable on Wayland.</li>
                </>
              )}
              {os === "macos" && (
                <>
                  <li>The app has a native menu with the usual shortcuts.</li>
                  <li>Passkeys are bound to this app and this Mac.</li>
                </>
              )}
              <li>
                Every app includes Pake's built-in site styles.{" "}
                {last?.runtime
                  ? "Content blocking in the app's settings blocks ads and trackers; custom CSS hides anything else."
                  : "Apps built with pake-cli don't block ads at the network level; use custom CSS to hide elements."}
              </li>
            </ul>
          </Card>
        </div>
      </div>

      <RemoveAppDialog app={removing ? app : null} onClose={() => setRemoving(false)} />
      <ConfirmDialog
        open={removingCopy !== null}
        title={`Remove the older copy of ${app.name}?`}
        confirmLabel="Remove older copy"
        destructive
        busy={removingBusy}
        onClose={() => setRemovingCopy(null)}
        onConfirm={async () => {
          if (!removingCopy) return;
          setRemovingBusy(true);
          try {
            await backend.removeOldCopy(app.id, removingCopy.id);
            toast({ tone: "success", title: "Older copy removed" });
            setRemovingCopy(null);
          } catch (e) {
            toast({ tone: "error", title: "Could not remove the older copy", text: errorMessage(e) });
          } finally {
            setRemovingBusy(false);
            void backend.oldCopies(app.id).then(setOldCopies).catch(() => {});
          }
        }}
      >
        {removingCopy && (
          <div className="stack stack--sm">
            <p className="muted">
              {removingCopy.kind === "macApp"
                ? "Nativy moves it to the Trash, so you can put it back."
                : `Nativy runs its uninstaller${removingCopy.kind === "nsis" ? " without its own screens" : ""}.${removingCopy.needsAdmin ? " Windows asks for administrator permission first." : ""}`}{" "}
              Quit the older copy first. Nativy's copy of {app.name} and its sign-ins stay.
            </p>
            <div className="mono small selectable">{removingCopy.location}</div>
          </div>
        )}
      </ConfirmDialog>
      <ConfirmDialog
        open={resetOpen}
        title={`Reset ${app.name}'s data?`}
        confirmLabel="Reset app data"
        destructive
        busy={resetting}
        onClose={() => setResetOpen(false)}
        onConfirm={async () => {
          setResetting(true);
          try {
            const removed = await backend.resetAppData(app.id);
            toast({ tone: "success", title: "App data reset", text: removed.length ? `${removed.length} folder(s) removed.` : "There was nothing to remove." });
            setResetOpen(false);
          } catch (e) {
            toast({ tone: "error", title: "Could not reset app data", text: errorMessage(e) });
          } finally {
            setResetting(false);
          }
        }}
      >
        <div className="stack stack--sm">
          <p className="muted">
            Signs you out of {app.name} and clears its cookies, storage, last page and window position. Quit the app first. This cannot be undone.
          </p>
          {resetPaths.length > 0 ? (
            <div className="mono small selectable" style={{ display: "grid", gap: 2 }}>
              {resetPaths.map((p) => (
                <span key={p}>{p}</span>
              ))}
            </div>
          ) : (
            <p className="small subtle">No stored data was found.</p>
          )}
        </div>
      </ConfirmDialog>
    </div>
  );
}

function FragmentRow({ label, children }: { label: string; children: ReactNode }) {
  return (
    <>
      <dt>{label}</dt>
      <dd>{children}</dd>
    </>
  );
}

const STEP_ICON = {
  ok: <CircleCheck size={15} aria-hidden />,
  warning: <AlertTriangle size={15} aria-hidden />,
  error: <CircleX size={15} aria-hidden />,
};

function StepList({ steps }: { steps: BuildStep[] }) {
  return (
    <ul className="steps" aria-label="What was done">
      {steps.map((step, i) => (
        <li className="step" key={i}>
          <span className={`step__icon step__icon--${step.tone}`}>{STEP_ICON[step.tone]}</span>
          <span className="step__label">{step.label}</span>
          <span className="step__detail selectable" title={step.detail}>
            {step.detail}
          </span>
        </li>
      ))}
    </ul>
  );
}
