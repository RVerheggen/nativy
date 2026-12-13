import { useMemo, useState, type RefObject } from "react";
import { ArrowRightLeft, LayoutGrid, List, Plus, RefreshCw, Search } from "lucide-react";
import { ApplicationGrid, EmptyState, ShortcutHint, type AppActions } from "../components/app";
import { Button, Callout, IconButton, Input } from "../components/controls";
import { useStore } from "../lib/store";
import { modKey } from "../lib/format";
import { canMoveToRuntime, type AppEntry } from "../lib/types";
import { RemoveAppDialog } from "./RemoveAppDialog";

const LAYOUT_KEY = "nativy.layout";
/** The runtime version whose Update apps banner was put off with Not now. */
const RUNTIME_PUT_OFF_KEY = "nativy.runtimeUpdatePutOff";

export function ApplicationsView({ searchRef }: { searchRef: RefObject<HTMLInputElement | null> }) {
  const { snapshot, navigate, openEditor, buildApp, cancelBuild, launchApp, revealApp, backend } = useStore();
  const [query, setQuery] = useState("");
  const [layout, setLayout] = useState<"list" | "grid">(() => (localStorage.getItem(LAYOUT_KEY) === "grid" ? "grid" : "list"));
  const [removing, setRemoving] = useState<AppEntry | null>(null);
  const [putOff, setPutOff] = useState(() => localStorage.getItem(RUNTIME_PUT_OFF_KEY));
  const apps = snapshot.apps;
  const mod = modKey(snapshot.platform.os);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    const sorted = [...apps].sort((a, b) => a.name.localeCompare(b.name));
    if (!q) return sorted;
    return sorted.filter((a) => a.name.toLowerCase().includes(q) || a.url.toLowerCase().includes(q));
  }, [apps, query]);

  const actions: AppActions = {
    open: (id) => navigate({ name: "app", id }),
    launch: (id) => void launchApp(id).catch(() => {}),
    build: (id) => {
      navigate({ name: "app", id });
      void buildApp(id).catch(() => {});
    },
    edit: (id) => openEditor({ mode: "edit", id }),
    reveal: (id) => void revealApp(id).catch(() => {}),
    remove: (id) => setRemoving(apps.find((a) => a.id === id) ?? null),
    unqueue: (id) => void cancelBuild(id).catch(() => {}),
  };

  // Apps already building or waiting to build are left out.
  const waiting = (a: AppEntry) => snapshot.building?.appId === a.id || snapshot.queue.includes(a.id);
  // Apps made from another runtime than the one this Nativy brings: its
  // version ends in a hash of the runtime's source, so any change counts,
  // even one for another system. Not now hides them until the next runtime;
  // each app's page still builds it again.
  const outdated =
    putOff === snapshot.runtimeVersion
      ? []
      : apps.filter((a) => a.lastBuild?.ok && a.lastBuild.runtime && a.lastBuild.runtimeVersion !== snapshot.runtimeVersion && !waiting(a));
  const putOffUpdate = () => {
    localStorage.setItem(RUNTIME_PUT_OFF_KEY, snapshot.runtimeVersion);
    setPutOff(snapshot.runtimeVersion);
  };
  // Apps built with pake-cli before 0.3.0.
  const movable = apps.filter((a) => !waiting(a) && canMoveToRuntime(a));
  const updateApps = () => {
    for (const app of [...outdated, ...movable]) void buildApp(app.id).catch(() => {});
  };
  const count = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;
  const banner =
    movable.length === 0
      ? {
          title: `${count(outdated.length, "app uses", "apps use")} an older runtime`,
          text: "This version of Nativy brings an updated runtime. Updating remakes each app in a moment; its logins and settings stay.",
          action: "Update apps",
        }
      : outdated.length === 0
        ? {
            title: `${count(movable.length, "app is", "apps are")} still built with pake-cli`,
            text: "Moving makes each app again from Nativy's runtime, in a moment and without build tools. Its sign-ins and settings come along, and its page then offers to remove the old copy.",
            action: "Move to the new runtime",
          }
        : {
            title: `${count(outdated.length + movable.length, "app", "apps")} can be updated`,
            text: `${count(outdated.length, "uses", "use")} an older runtime and ${count(movable.length, "is", "are")} still built with pake-cli. Updating makes each again from Nativy's runtime in a moment; sign-ins and settings stay, and an app moved from pake-cli then offers to remove its old copy.`,
            action: "Update apps",
          };

  const setLayoutPersist = (l: "list" | "grid") => {
    setLayout(l);
    localStorage.setItem(LAYOUT_KEY, l);
  };

  return (
    <div className="page">
      <header className="page-header">
        <div className="page-header__titles">
          <h1>Applications</h1>
          <p className="page-header__subtitle">
            {apps.length === 0
              ? "Websites you turn into desktop apps appear here."
              : `${apps.length} ${apps.length === 1 ? "application" : "applications"}`}
          </p>
        </div>
        {apps.length > 0 && (
          <div className="page-header__actions">
            <Button variant="primary" icon={<Plus size={16} />} onClick={() => openEditor({ mode: "create" })}>
              New application
            </Button>
          </div>
        )}
      </header>

      {apps.length === 0 ? (
        <EmptyState
          title="Your desktop starts here."
          actions={
            <Button variant="primary" icon={<Plus size={16} />} onClick={() => openEditor({ mode: "create" })}>
              Create application
            </Button>
          }
        >
          Create your first application by entering a website URL.
        </EmptyState>
      ) : (
        <>
          {(outdated.length > 0 || movable.length > 0) && (
            <div className="page-notice">
              <Callout icon={movable.length ? <ArrowRightLeft size={16} /> : <RefreshCw size={16} />} title={banner.title}>
                <p>{banner.text} Close the apps first.</p>
                <div className="row" style={{ marginTop: 8 }}>
                  <Button size="sm" variant="primary" icon={movable.length ? <ArrowRightLeft size={14} /> : <RefreshCw size={14} />} onClick={updateApps}>
                    {banner.action}
                  </Button>
                  {/* Moving off pake-cli can't be put off (NEXT_STEPS.md, Decided). */}
                  {movable.length === 0 && (
                    <Button size="sm" variant="ghost" onClick={putOffUpdate}>
                      Not now
                    </Button>
                  )}
                </div>
              </Callout>
            </div>
          )}
          <div className="toolbar">
            <div className="input-group input-group--suffix toolbar__search">
              <Search size={15} className="input-group__icon" aria-hidden />
              <Input
                ref={searchRef}
                type="search"
                placeholder="Search applications"
                aria-label="Search applications"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                onKeyDown={(e) => e.key === "Escape" && setQuery("")}
              />
              <span className="input-group__suffix" aria-hidden>
                <ShortcutHint keys={[mod, "F"]} />
              </span>
            </div>
            <IconButton label="List view" aria-pressed={layout === "list"} onClick={() => setLayoutPersist("list")}>
              <List size={16} />
            </IconButton>
            <IconButton label="Grid view" aria-pressed={layout === "grid"} onClick={() => setLayoutPersist("grid")}>
              <LayoutGrid size={16} />
            </IconButton>
          </div>
          {filtered.length === 0 ? (
            <EmptyState title="No matches" mark={false} compact>
              No application matches “{query}”.
            </EmptyState>
          ) : (
            <ApplicationGrid
              apps={filtered}
              layout={layout}
              iconSrc={(a) => (a.icon ? backend.iconUrl(a.icon) || null : null)}
              actions={actions}
              queue={snapshot.queue}
            />
          )}
        </>
      )}
      <RemoveAppDialog app={removing} onClose={() => setRemoving(null)} />
    </div>
  );
}
