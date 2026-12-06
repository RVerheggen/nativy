// Nativy-specific components: AppIcon, StatusBadge, ApplicationItem,
// ApplicationGrid, Sidebar, NavigationItem, EmptyState, SettingsSection.

import type { ReactNode } from "react";
import {
  AlertCircle,
  CheckCircle2,
  Circle,
  Clock,
  FolderOpen,
  Hammer,
  Info,
  LayoutGrid,
  ListX,
  Loader2,
  MoreHorizontal,
  PanelLeftClose,
  PanelLeftOpen,
  Pencil,
  Play,
  Plus,
  RefreshCw,
  Settings as SettingsIcon,
  Trash2,
} from "lucide-react";
import symbolUrl from "../assets/brand/nativy-symbol.svg";
import type { AppEntry, AppStatus } from "../lib/types";
import { displayUrl } from "../lib/format";
import { Badge, IconButton, Kbd, type BadgeTone } from "./controls";
import { DropdownMenu, type MenuItem } from "./overlays";
import { BrandLockup, BrandSymbol } from "./brand";

/** Stable tint for an app without an icon, derived from its name. */
export function iconTint(name: string): number {
  let h = 0;
  for (const ch of name.trim().toLowerCase()) h = (h * 31 + ch.codePointAt(0)!) >>> 0;
  return h % 8;
}

function monogram(name: string): string {
  const first = [...name.trim()][0];
  return first ? first.toLocaleUpperCase() : "?";
}

export function AppIcon({ app, src, size = "md" }: { app: Pick<AppEntry, "name">; src?: string | null; size?: "md" | "lg" | "xl" }) {
  const cls = `app-icon${size !== "md" ? ` app-icon--${size}` : ""}${src ? " app-icon--image" : ""}`;
  return (
    <span className={cls} data-tint={src ? undefined : iconTint(app.name)} aria-hidden>
      {src ? <img src={src} alt="" draggable={false} /> : monogram(app.name)}
    </span>
  );
}

const STATUS: Record<AppStatus, { label: string; tone: BadgeTone; icon: ReactNode }> = {
  draft: { label: "Not built", tone: "neutral", icon: <Circle size={10} aria-hidden /> },
  building: { label: "Building", tone: "primary", icon: <Loader2 size={11} className="spin" aria-hidden /> },
  ready: { label: "Ready", tone: "success", icon: <CheckCircle2 size={11} aria-hidden /> },
  failed: { label: "Build failed", tone: "danger", icon: <AlertCircle size={11} aria-hidden /> },
  outdated: { label: "Needs rebuild", tone: "warning", icon: <RefreshCw size={11} aria-hidden /> },
};

const QUEUED = { label: "Queued", tone: "neutral" as BadgeTone, icon: <Clock size={11} aria-hidden /> };

/** Status with an icon and text, never colour alone (Design.md §14).
 *  `queued`: the app waits for another build to finish. */
export function StatusBadge({ status, queued = false }: { status: AppStatus; queued?: boolean }) {
  const s = queued && status !== "building" ? QUEUED : STATUS[status];
  return (
    <Badge tone={s.tone} icon={s.icon}>
      {s.label}
    </Badge>
  );
}

export interface AppActions {
  open: (id: string) => void;
  launch: (id: string) => void;
  build: (id: string) => void;
  edit: (id: string) => void;
  reveal: (id: string) => void;
  remove: (id: string) => void;
  /** Take a waiting app out of the build queue. */
  unqueue: (id: string) => void;
}

function menuItems(app: AppEntry, a: AppActions, queued: boolean): MenuItem[] {
  const built = app.artifacts.length > 0;
  return [
    { label: "Edit…", icon: <Pencil size={15} />, onSelect: () => a.edit(app.id), disabled: app.status === "building" },
    queued
      ? { label: "Remove from build queue", icon: <ListX size={15} />, onSelect: () => a.unqueue(app.id) }
      : {
          label: built ? "Rebuild" : "Build",
          icon: <Hammer size={15} />,
          onSelect: () => a.build(app.id),
          disabled: app.status === "building",
        },
    { label: "Show build output", icon: <FolderOpen size={15} />, onSelect: () => a.reveal(app.id), disabled: !built },
    {
      label: "Remove…",
      icon: <Trash2 size={15} />,
      onSelect: () => a.remove(app.id),
      danger: true,
      separatorBefore: true,
      disabled: app.status === "building",
    },
  ];
}

function PrimaryAction({ app, actions, queued }: { app: AppEntry; actions: AppActions; queued: boolean }) {
  if (app.artifacts.length > 0)
    return (
      <IconButton label={`Launch ${app.name}`} onClick={() => actions.launch(app.id)}>
        <Play size={16} />
      </IconButton>
    );
  if (queued)
    return (
      <IconButton label={`Remove ${app.name} from the build queue`} onClick={() => actions.unqueue(app.id)}>
        <ListX size={16} />
      </IconButton>
    );
  return (
    <IconButton label={`Build ${app.name}`} onClick={() => actions.build(app.id)} disabled={app.status === "building"}>
      <Hammer size={16} />
    </IconButton>
  );
}

export function ApplicationItem({
  app,
  iconSrc,
  actions,
  queued,
}: {
  app: AppEntry;
  iconSrc: string | null;
  actions: AppActions;
  queued: boolean;
}) {
  return (
    <li className="app-row">
      <button type="button" className="app-row__main" onClick={() => actions.open(app.id)} aria-label={`${app.name}, open details`}>
        <AppIcon app={app} src={iconSrc} />
        <span className="app-row__text">
          <span className="app-row__name truncate">{app.name}</span>
          <span className="app-row__url truncate">{displayUrl(app)}</span>
        </span>
      </button>
      <StatusBadge status={app.status} queued={queued} />
      <span className="app-row__actions">
        <PrimaryAction app={app} actions={actions} queued={queued} />
        <DropdownMenu
          items={menuItems(app, actions, queued)}
          trigger={(props) => (
            <IconButton label={`More actions for ${app.name}`} tooltip={false} {...props}>
              <MoreHorizontal size={16} />
            </IconButton>
          )}
        />
      </span>
    </li>
  );
}

export function ApplicationTile({ app, iconSrc, actions, queued }: { app: AppEntry; iconSrc: string | null; actions: AppActions; queued: boolean }) {
  return (
    <li className="app-tile">
      <div className="app-tile__top">
        <AppIcon app={app} src={iconSrc} size="lg" />
        <span className="app-tile__menu">
          <DropdownMenu
            items={menuItems(app, actions, queued)}
            trigger={(props) => (
              <IconButton label={`More actions for ${app.name}`} size="sm" tooltip={false} {...props}>
                <MoreHorizontal size={16} />
              </IconButton>
            )}
          />
        </span>
      </div>
      <button type="button" className="app-tile__open" onClick={() => actions.open(app.id)}>
        <span className="app-row__name truncate">{app.name}</span>
        <span className="app-row__url truncate">{displayUrl(app)}</span>
      </button>
      <div>
        <StatusBadge status={app.status} queued={queued} />
      </div>
    </li>
  );
}

export function ApplicationGrid({
  apps,
  layout,
  iconSrc,
  actions,
  queue,
}: {
  apps: AppEntry[];
  layout: "list" | "grid";
  iconSrc: (app: AppEntry) => string | null;
  actions: AppActions;
  /** Apps waiting to build. */
  queue: string[];
}) {
  if (layout === "grid")
    return (
      <ul className="app-grid" aria-label="Applications" style={{ listStyle: "none", margin: 0, padding: 0 }}>
        {apps.map((app) => (
          <ApplicationTile key={app.id} app={app} iconSrc={iconSrc(app)} actions={actions} queued={queue.includes(app.id)} />
        ))}
      </ul>
    );
  return (
    <ul className="app-list" aria-label="Applications" style={{ listStyle: "none", margin: 0, padding: 0 }}>
      {apps.map((app) => (
        <ApplicationItem key={app.id} app={app} iconSrc={iconSrc(app)} actions={actions} queued={queue.includes(app.id)} />
      ))}
    </ul>
  );
}

export function NavigationItem({
  icon,
  label,
  current,
  onClick,
  hint,
  count,
  title,
}: {
  icon: ReactNode;
  label: string;
  current?: boolean;
  onClick: () => void;
  hint?: string;
  count?: number;
  title?: string;
}) {
  return (
    <button type="button" className="nav-item" aria-current={current ? "page" : undefined} onClick={onClick} title={title ?? label}>
      {icon}
      <span className="nav-item__label">{label}</span>
      {count !== undefined && <span className="nav-item__count">{count}</span>}
      {hint && <span className="nav-item__hint">{hint}</span>}
    </button>
  );
}

export type NavTarget = "apps" | "create" | "settings" | "about";

export function Sidebar({
  current,
  onNavigate,
  appCount,
  mod,
  buildStatus,
  updateStatus,
  collapsed,
  onToggle,
  version,
  pakeVersion,
}: {
  current: NavTarget;
  onNavigate: (t: NavTarget) => void;
  appCount: number;
  mod: string;
  buildStatus?: ReactNode;
  updateStatus?: ReactNode;
  collapsed: boolean;
  onToggle: () => void;
  version: string;
  pakeVersion: string;
}) {
  const toggleLabel = collapsed ? "Expand sidebar" : "Collapse sidebar";
  return (
    <nav className={`sidebar${collapsed ? " sidebar--collapsed" : ""}`} aria-label="Main">
      <div className="sidebar__brand">
        {collapsed ? <BrandSymbol size={26} /> : <BrandLockup height={28} />}
        <IconButton
          label={toggleLabel}
          size="sm"
          tooltip={false}
          title={`${toggleLabel} (${mod}+B)`}
          aria-expanded={!collapsed}
          className="sidebar__toggle"
          onClick={onToggle}
        >
          {collapsed ? <PanelLeftOpen size={16} /> : <PanelLeftClose size={16} />}
        </IconButton>
      </div>
      <div className="sidebar__section">
        <NavigationItem
          icon={<LayoutGrid size={16} aria-hidden />}
          label="Applications"
          title={`Applications (${mod}+1)`}
          count={appCount}
          current={current === "apps"}
          onClick={() => onNavigate("apps")}
        />
        <NavigationItem
          icon={<Plus size={16} aria-hidden />}
          label="Create application"
          title={`Create application (${mod}+N)`}
          current={current === "create"}
          onClick={() => onNavigate("create")}
        />
      </div>
      <div className="sidebar__spacer" />
      {buildStatus}
      {updateStatus}
      <div className="sidebar__section">
        <NavigationItem
          icon={<SettingsIcon size={16} aria-hidden />}
          label="Settings"
          title={`Settings (${mod}+,)`}
          current={current === "settings"}
          onClick={() => onNavigate("settings")}
        />
        <NavigationItem icon={<Info size={16} aria-hidden />} label="About Nativy" current={current === "about"} onClick={() => onNavigate("about")} />
      </div>
      <p className="sidebar__version" title={`Nativy ${version}, builds with pake-cli ${pakeVersion}`}>
        {collapsed ? `v${version.split(" ")[0]}` : `Version ${version}`}
      </p>
    </nav>
  );
}

export function EmptyState({
  title,
  children,
  actions,
  mark = true,
  compact,
}: {
  title: string;
  children?: ReactNode;
  actions?: ReactNode;
  mark?: boolean;
  compact?: boolean;
}) {
  return (
    <div className={`empty${compact ? " empty--compact" : ""}`}>
      {mark && <img className="empty__mark" src={symbolUrl} alt="" />}
      <h2>{title}</h2>
      {children && <p>{children}</p>}
      {actions && <div className="empty__actions">{actions}</div>}
    </div>
  );
}

export function SettingsSection({ title, description, children }: { title: string; description?: string; children: ReactNode }) {
  return (
    <section className="settings-section" aria-labelledby={`s-${title}`}>
      <div className="settings-section__intro">
        <h2 id={`s-${title}`}>{title}</h2>
        {description && <p>{description}</p>}
      </div>
      <div className="settings-section__body">{children}</div>
    </section>
  );
}

export function ShortcutHint({ keys }: { keys: string[] }) {
  return (
    <span className="row" style={{ gap: 3 }}>
      {keys.map((k) => (
        <Kbd key={k}>{k}</Kbd>
      ))}
    </span>
  );
}
