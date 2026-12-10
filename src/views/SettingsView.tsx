import { useEffect, useState, type ReactNode } from "react";
import { AlertCircle, ArrowUpCircle, FolderOpen, Monitor, Moon, RefreshCw, Sun } from "lucide-react";
import { SettingsSection } from "../components/app";
import { Button, SegmentedControl, SwitchRow } from "../components/controls";
import { ConfirmDialog, useToast } from "../components/overlays";
import { useStore } from "../lib/store";
import { formatBytes, formatRelative } from "../lib/format";
import { useUpdates } from "../lib/updates";
import { errorMessage, type Settings, type ThemePreference } from "../lib/types";

export function SettingsView() {
  const { snapshot, saveSettings, backend } = useStore();
  const toast = useToast();
  const s = snapshot.settings;
  // The cargo cache pake-cli builds left before 0.3.0; offered for removal
  // while it is there.
  const [cacheSize, setCacheSize] = useState<number | null>(null);
  const [clearOpen, setClearOpen] = useState(false);
  const [clearing, setClearing] = useState(false);

  const save = (patch: Partial<Settings>) => void saveSettings({ ...s, ...patch }).catch(() => {});

  useEffect(() => {
    void backend.getCacheSize().then(setCacheSize).catch(() => setCacheSize(null));
  }, [backend]);

  return (
    <div className="page">
      <header className="page-header">
        <div className="page-header__titles">
          <h1>Settings</h1>
          <p className="page-header__subtitle">Appearance, updates and how apps are made.</p>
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
        {!!cacheSize && (
          <div className="row row--wrap">
            <div className="grow">
              <p className="small" style={{ fontWeight: 500 }}>
                pake-cli build cache <span className="muted">· {formatBytes(cacheSize)}</span>
              </p>
              <p className="small muted">Left from building apps with pake-cli before Nativy 0.3.0. Nothing uses it any more.</p>
            </div>
            <Button size="sm" variant="ghost" icon={<FolderOpen size={14} />} onClick={() => void backend.revealPath("cache").catch(() => {})}>
              Open
            </Button>
            <Button size="sm" onClick={() => setClearOpen(true)}>
              Remove…
            </Button>
          </div>
        )}
      </SettingsSection>

      <ConfirmDialog
        open={clearOpen}
        title="Remove the pake-cli build cache?"
        confirmLabel="Remove"
        busy={clearing}
        onClose={() => setClearOpen(false)}
        onConfirm={async () => {
          setClearing(true);
          try {
            await backend.clearBuildCache();
            setCacheSize(0);
            setClearOpen(false);
            toast({ tone: "success", title: "Build cache removed" });
          } catch (e) {
            toast({ tone: "error", title: "Could not remove the cache", text: errorMessage(e) });
          } finally {
            setClearing(false);
          }
        }}
      >
        <p className="muted">
          Frees {cacheSize !== null ? formatBytes(cacheSize) : "the space"} used by the compiled dependencies of earlier pake-cli builds. Your apps
          are not affected.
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
