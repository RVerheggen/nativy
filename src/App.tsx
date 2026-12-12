import { useCallback, useEffect, useRef, useState } from "react";
import { ArrowUpCircle, Loader2 } from "lucide-react";
import { Sidebar, type NavTarget } from "./components/app";
import { ToastProvider } from "./components/overlays";
import { StoreProvider, useStore } from "./lib/store";
import { useTheme } from "./lib/theme";
import { UpdateProvider, useUpdates } from "./lib/updates";
import { modKey } from "./lib/format";
import { AboutView } from "./views/AboutView";
import { AppDetailsView } from "./views/AppDetailsView";
import { AppEditorDialog } from "./views/AppEditorDialog";
import { OpenedFileDialog } from "./views/OpenedFileDialog";
import { ApplicationsView } from "./views/ApplicationsView";
import { SettingsView } from "./views/SettingsView";
import { UpdateDialog } from "./views/UpdateDialog";
import { QuitDialog } from "./views/QuitDialog";

const SIDEBAR_KEY = "nativy.sidebar";

/** Collapsed or expanded, remembered per machine. Without a saved choice the
    sidebar starts collapsed only in a narrow window. */
function useSidebar() {
  const [collapsed, setCollapsed] = useState(() => {
    const saved = localStorage.getItem(SIDEBAR_KEY);
    if (saved === "collapsed") return true;
    if (saved === "expanded") return false;
    return window.innerWidth < 860;
  });
  const toggle = useCallback(() => {
    setCollapsed((c) => {
      localStorage.setItem(SIDEBAR_KEY, c ? "expanded" : "collapsed");
      return !c;
    });
  }, []);
  return [collapsed, toggle] as const;
}

/** Sidebar notice for an available update; opens the update dialog. */
function UpdateNotice({ collapsed }: { collapsed: boolean }) {
  const { available, openDialog } = useUpdates();
  if (!available) return null;
  const label = `Update to ${available.version}`;
  return (
    <button type="button" className="sidebar__update" onClick={openDialog} title={collapsed ? label : undefined} aria-label={`${label}. See what's new.`}>
      <ArrowUpCircle size={16} aria-hidden />
      <span className="sidebar__update-text">{label}</span>
    </button>
  );
}

function Shell() {
  const { snapshot, route, navigate, editor, openEditor, backend } = useStore();
  const searchRef = useRef<HTMLInputElement>(null);
  const mainRef = useRef<HTMLElement>(null);
  useTheme(snapshot.settings.theme, backend);
  const os = snapshot.platform.os;
  const [collapsed, toggleSidebar] = useSidebar();

  // Global shortcuts: ⌘/Ctrl+N new, +F search, +, settings, +1 applications,
  // +B sidebar.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const mod = os === "macos" ? e.metaKey : e.ctrlKey;
      if (!mod || e.altKey || e.shiftKey) return;
      if (document.querySelector("dialog[open]")) return;
      const key = e.key.toLowerCase();
      if (key === "n") {
        e.preventDefault();
        openEditor({ mode: "create" });
      } else if (key === ",") {
        e.preventDefault();
        navigate({ name: "settings" });
      } else if (key === "1") {
        e.preventDefault();
        navigate({ name: "apps" });
      } else if (key === "b") {
        e.preventDefault();
        toggleSidebar();
      } else if (key === "f") {
        e.preventDefault();
        if (route.name !== "apps") navigate({ name: "apps" });
        requestAnimationFrame(() => searchRef.current?.focus());
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [os, openEditor, navigate, route.name, toggleSidebar]);

  // Move focus to the new page for screen-reader and keyboard users.
  useEffect(() => {
    mainRef.current?.scrollTo({ top: 0 });
    const heading = mainRef.current?.querySelector<HTMLElement>("h1");
    if (heading) {
      heading.tabIndex = -1;
      heading.focus({ preventScroll: true });
    }
  }, [route]);

  const current: NavTarget = editor?.mode === "create" ? "create" : route.name === "app" ? "apps" : route.name;
  const buildingApp = snapshot.building ? snapshot.apps.find((a) => a.id === snapshot.building?.appId) : undefined;

  return (
    <div className={`shell${collapsed ? " shell--collapsed" : ""}`}>
      <a href="#main" className="skip-link">
        Skip to content
      </a>
      <Sidebar
        current={current}
        appCount={snapshot.apps.length}
        mod={modKey(os)}
        collapsed={collapsed}
        onToggle={toggleSidebar}
        version={snapshot.version}
        updateStatus={<UpdateNotice collapsed={collapsed} />}
        onNavigate={(t) => (t === "create" ? openEditor({ mode: "create" }) : navigate({ name: t }))}
        buildStatus={
          buildingApp && (
            <button
              type="button"
              className="sidebar__build"
              style={{ cursor: "pointer", textAlign: "left", color: "inherit" }}
              onClick={() => navigate({ name: "app", id: buildingApp.id })}
              aria-label={`Building ${buildingApp.name}${snapshot.queue.length ? `, ${snapshot.queue.length} waiting` : ""}. Show progress.`}
              title={collapsed ? `Building ${buildingApp.name}` : undefined}
            >
              <span className="row">
                <Loader2 size={14} className="spin" style={{ color: "var(--color-primary)" }} aria-hidden />
                <span className="sidebar__build-text truncate">
                  Building {buildingApp.name}
                  {snapshot.queue.length > 0 && <span className="subtle"> · {snapshot.queue.length} waiting</span>}
                </span>
              </span>
              <span className="progress" aria-hidden />
            </button>
          )
        }
      />
      <main id="main" className="main" ref={mainRef} key={route.name === "app" ? `app-${route.id}` : route.name}>
        {route.name === "apps" && <ApplicationsView searchRef={searchRef} />}
        {route.name === "app" && <AppDetailsView id={route.id} />}
        {route.name === "settings" && <SettingsView />}
        {route.name === "about" && <AboutView />}
      </main>
      <AppEditorDialog />
      <OpenedFileDialog />
      <UpdateDialog />
      <QuitDialog />
    </div>
  );
}

export function App() {
  return (
    <ToastProvider>
      <StoreProvider
        fallback={(error) => (
          <div className="loading-screen" role="status">
            {error ? <p>Nativy could not start: {error}</p> : <Loader2 size={20} className="spin" aria-label="Loading" />}
          </div>
        )}
      >
        <UpdateProvider>
          <Shell />
        </UpdateProvider>
      </StoreProvider>
    </ToastProvider>
  );
}
