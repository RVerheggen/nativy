import { useCallback, useEffect, useState, type ReactNode } from "react";
import { AlertCircle, AlertTriangle, ArrowUpCircle, CheckCircle2, ChevronDown, ChevronRight, Folder, FolderOpen, Monitor, Moon, RefreshCw, Sun, Wrench } from "lucide-react";
import { SettingsSection } from "../components/app";
import { Button, Field, Input, SegmentedControl, Select, SwitchRow } from "../components/controls";
import { ConfirmDialog, useToast } from "../components/overlays";
import { useStore } from "../lib/store";
import { formatBytes, formatRelative } from "../lib/format";
import { useUpdates } from "../lib/updates";
import { errorMessage, type CliSource, type EnvReport, type Settings, type ThemePreference } from "../lib/types";

export function SettingsView() {
  const { snapshot, saveSettings, backend } = useStore();
  const toast = useToast();
  const s = snapshot.settings;
  const [env, setEnv] = useState<EnvReport | null>(null);
  const [checking, setChecking] = useState(false);
  const [cacheSize, setCacheSize] = useState<number | null>(null);
  const [clearOpen, setClearOpen] = useState(false);
  const [clearing, setClearing] = useState(false);
  const [customPath, setCustomPath] = useState(s.cliCustomPath);
  // With pake-cli off, its settings fold away and its check waits until opened.
  const [pakeOpen, setPakeOpen] = useState(false);
  const pakeShown = s.buildWithPakeCli || pakeOpen;

  const save = (patch: Partial<Settings>) => void saveSettings({ ...s, ...patch }).catch(() => {});

  const runCheck = useCallback(async () => {
    setChecking(true);
    try {
      setEnv(await backend.checkEnvironment());
    } catch (e) {
      toast({ tone: "error", title: "The build tools check failed", text: errorMessage(e) });
    } finally {
      setChecking(false);
    }
  }, [backend, toast]);

  useEffect(() => {
    if (!pakeShown) return;
    void runCheck();
    void backend.getCacheSize().then(setCacheSize).catch(() => setCacheSize(null));
  }, [runCheck, backend, s.cliSource, s.cliCustomPath, pakeShown]);

  const building = snapshot.building !== null;

  return (
    <div className="page">
      <header className="page-header">
        <div className="page-header__titles">
          <h1>Settings</h1>
          <p className="page-header__subtitle">Appearance, updates, how apps are made, and pake-cli builds.</p>
        </div>
      </header>

      <SettingsSection title="Appearance" description="Nativy follows your system unless you pick a theme.">
        <SegmentedControl<ThemePreference>
          label="Theme"
          value={s.theme}
          onChange={(theme) => save({ theme })}
          options={[
            { value: "system", label: "System", icon: <Monitor size={14} aria-hidden /> },
            { value: "light", label: "Light", icon: <Sun size={14} aria-hidden /> },
            { value: "dark", label: "Dark", icon: <Moon size={14} aria-hidden /> },
          ]}
        />
      </SettingsSection>

      <UpdatesSection version={snapshot.version} />

      <SettingsSection title="Apps" description="How Nativy makes apps.">
        <SwitchRow
          id="site-icons"
          checked={s.siteIcons}
          onChange={(v) => save({ siteIcons: v })}
          label="Use each site's own icon"
          description="Apps without an image get the icon the website itself offers, else a monogram. Nativy asks only the site, never a logo service."
        />
        <SwitchRow
          id="notify"
          checked={s.notifyOnComplete}
          onChange={(v) => save({ notifyOnComplete: v })}
          label="Notify me when a build finishes"
          description="Shown when Nativy is in the background."
        />
      </SettingsSection>

      <SettingsSection
        title="pake-cli (legacy)"
        description={
          s.buildWithPakeCli
            ? "Every app is compiled with pake-cli, which needs Node.js, Rust and your platform's native tools."
            : "Apps are made from Nativy's runtime without build tools. pake-cli still compiles WebAssembly apps and debug builds."
        }
      >
        <SwitchRow
          id="pake-cli-builds"
          checked={s.buildWithPakeCli}
          onChange={(v) => save({ buildWithPakeCli: v })}
          label="Build with pake-cli (legacy)"
          description="Compile every app with pake-cli instead, as before Nativy had its own runtime."
        />
        {!s.buildWithPakeCli && (
          <Button
            size="sm"
            variant="ghost"
            style={{ alignSelf: "flex-start", marginLeft: -12 }}
            icon={pakeOpen ? <ChevronDown size={14} aria-hidden /> : <ChevronRight size={14} aria-hidden />}
            aria-expanded={pakeOpen}
            onClick={() => setPakeOpen((v) => !v)}
          >
            {pakeOpen ? "Hide pake-cli settings" : "Show pake-cli settings"}
          </Button>
        )}
        {pakeShown && (
          <>
            <Field
              label="Output folder"
              htmlFor="output-dir"
              help="Each app gets its own folder inside it; only the newest build is kept."
            >
              <div className="input-row">
                <Input id="output-dir" mono readOnly value={s.outputDir ?? snapshot.defaultOutputDir} aria-describedby="output-dir-help" />
                <Button
                  icon={<Folder size={15} />}
                  onClick={async () => {
                    const p = await backend.pickFolder("Choose the output folder");
                    if (p) save({ outputDir: p });
                  }}
                >
                  Change…
                </Button>
                <Button variant="ghost" icon={<FolderOpen size={15} />} onClick={() => void backend.revealPath("output").catch(() => {})}>
                  Open
                </Button>
              </div>
              {s.outputDir && (
                <Button size="sm" variant="ghost" style={{ alignSelf: "flex-start", marginLeft: -12 }} onClick={() => save({ outputDir: null })}>
                  Use the default folder
                </Button>
              )}
            </Field>

            <Field
              label="pake-cli"
              htmlFor="cli-source"
              help={`Nativy is tested with pake-cli ${snapshot.pakeVersion}. Automatic uses a global install of that version, otherwise npx.`}
            >
              <Select
                id="cli-source"
                value={s.cliSource}
                aria-describedby="cli-source-help"
                onChange={(e) => save({ cliSource: e.target.value as CliSource })}
                options={[
                  { value: "auto", label: "Automatic" },
                  { value: "global", label: `Global pake (must be ${snapshot.pakeVersion.split(".").slice(0, 2).join(".")}.x)` },
                  { value: "npx", label: `npx pake-cli@${snapshot.pakeVersion}` },
                  { value: "custom", label: "Custom executable" },
                ]}
              />
            </Field>
            {s.cliSource === "custom" && (
              <Field label="pake executable" htmlFor="cli-path">
                <div className="input-row">
                  <Input
                    id="cli-path"
                    mono
                    value={customPath}
                    placeholder="Path to pake"
                    onChange={(e) => setCustomPath(e.target.value)}
                    onBlur={() => customPath !== s.cliCustomPath && save({ cliCustomPath: customPath })}
                  />
                  <Button
                    onClick={async () => {
                      const p = await backend.pickFile([], "Choose the pake executable");
                      if (p) {
                        setCustomPath(p);
                        save({ cliCustomPath: p });
                      }
                    }}
                  >
                    Browse…
                  </Button>
                </div>
              </Field>
            )}

            <SwitchRow
              id="cn-mirror"
              checked={s.useCnMirror}
              onChange={(v) => save({ useCnMirror: v })}
              label="Use mirrors in China"
              description="Downloads npm and Rust packages from Chinese mirrors (PAKE_USE_CN_MIRROR)."
            />
          <div className="card card--padded">
            <div className="row" style={{ marginBottom: 12 }}>
              <div className="grow">
                <p className="small" style={{ fontWeight: 500 }}>
                  Build tools
                </p>
                <p className="small muted" aria-live="polite">
                  {checking
                    ? "Checking…"
                    : env
                      ? env.ready
                        ? "Ready to build."
                        : `Something is missing; ${s.buildWithPakeCli ? "builds" : "pake-cli builds"} will fail until it is installed.`
                      : ""}
                </p>
              </div>
              <Button size="sm" icon={<RefreshCw size={14} />} loading={checking} onClick={() => void runCheck()}>
                Check again
              </Button>
            </div>
            {env?.checks.map((c) => (
              <div className="check" key={c.id}>
                <span className={`check__icon--${c.status}`} aria-hidden>
                  {c.status === "ok" ? <CheckCircle2 size={16} /> : c.status === "warning" ? <AlertTriangle size={16} /> : <AlertCircle size={16} />}
                </span>
                <div className="grow">
                  <p className="small" style={{ fontWeight: 500 }}>
                    {c.label}
                    <span className="sr-only">: {c.status === "ok" ? "found" : c.status === "warning" ? "warning" : "missing"}</span>
                  </p>
                  <p className="small muted selectable">{c.detail}</p>
                  {c.hint && c.status !== "ok" && <p className="small selectable">{c.hint}</p>}
                </div>
                {c.fix === "clear-lock" && (
                  <Button
                    size="sm"
                    icon={<Wrench size={14} />}
                    disabled={building}
                    onClick={async () => {
                      try {
                        await backend.clearBuildLock();
                        toast({ tone: "success", title: "Build lock cleared" });
                        void runCheck();
                      } catch (e) {
                        toast({ tone: "error", title: "Could not clear the lock", text: errorMessage(e) });
                      }
                    }}
                  >
                    Clear lock
                  </Button>
                )}
              </div>
            ))}
          </div>
          <div className="row row--wrap">
            <div className="grow">
              <p className="small" style={{ fontWeight: 500 }}>
                Build cache {cacheSize !== null && <span className="muted">· {formatBytes(cacheSize)}</span>}
              </p>
              <p className="small muted mono selectable truncate" title={snapshot.cacheDir}>
                {snapshot.cacheDir}
              </p>
            </div>
            <Button size="sm" variant="ghost" icon={<FolderOpen size={14} />} onClick={() => void backend.revealPath("cache").catch(() => {})}>
              Open
            </Button>
            <Button size="sm" onClick={() => setClearOpen(true)} disabled={building || !cacheSize}>
              Clear cache…
            </Button>
          </div>
          </>
        )}
      </SettingsSection>

      <SettingsSection title="Storage" description="Nativy's library, icons and logs.">
        <div className="row row--wrap">
          <div className="grow">
            <p className="small" style={{ fontWeight: 500 }}>
              Nativy data
            </p>
            <p className="small muted mono selectable truncate" title={snapshot.dataDir}>
              {snapshot.dataDir}
            </p>
          </div>
          <Button size="sm" variant="ghost" icon={<FolderOpen size={14} />} onClick={() => void backend.revealPath("data").catch(() => {})}>
            Open
          </Button>
        </div>
      </SettingsSection>

      <ConfirmDialog
        open={clearOpen}
        title="Clear the build cache?"
        confirmLabel="Clear cache"
        busy={clearing}
        onClose={() => setClearOpen(false)}
        onConfirm={async () => {
          setClearing(true);
          try {
            await backend.clearBuildCache();
            setCacheSize(0);
            setClearOpen(false);
            toast({ tone: "success", title: "Build cache cleared" });
          } catch (e) {
            toast({ tone: "error", title: "Could not clear the cache", text: errorMessage(e) });
          } finally {
            setClearing(false);
          }
        }}
      >
        <p className="muted">
          Frees {cacheSize !== null ? formatBytes(cacheSize) : "the space"} used by compiled dependencies. Built apps are not affected; the next build
          takes longer.
        </p>
      </ConfirmDialog>
    </div>
  );
}

function UpdatesSection({ version }: { version: string }) {
  const { check, available, checkNow, openDialog } = useUpdates();
  const checking = check.phase === "checking";
  let status: ReactNode = "Nativy checks for a new version every few hours.";
  if (check.phase === "current") status = <>Nativy is up to date. Checked {formatRelative(check.at)}.</>;
  if (check.phase === "error")
    status = (
      <span className="row" style={{ gap: 6, color: "var(--color-danger)" }}>
        <AlertCircle size={14} aria-hidden /> Could not check: {check.message}
      </span>
    );
  if (available && check.phase !== "checking") status = <>Version {available.version} is available.</>;

  return (
    <SettingsSection title="Updates" description="Updates come from Nativy's GitHub releases and are verified before they install.">
      <div className="row row--wrap">
        <div className="grow">
          <p className="small" style={{ fontWeight: 500 }}>
            Nativy {version}
          </p>
          <p className="small muted" role="status">
            {checking ? "Checking for updates…" : status}
          </p>
        </div>
        {available && (
          <Button size="sm" variant="primary" icon={<ArrowUpCircle size={14} />} onClick={openDialog}>
            See update
          </Button>
        )}
        <Button size="sm" icon={<RefreshCw size={14} />} loading={checking} onClick={() => void checkNow()}>
          Check for updates
        </Button>
      </div>
    </SettingsSection>
  );
}
