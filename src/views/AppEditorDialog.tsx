import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { ChevronRight, File, FileDown, Folder, Globe, ImagePlus, Info, Plus, Puzzle, ShieldAlert, X } from "lucide-react";
import { AppIcon } from "../components/app";
import {
  Badge,
  Button,
  Callout,
  Checkbox,
  Field,
  FieldMessages,
  Input,
  SegmentedControl,
  Select,
  SwitchRow,
  Textarea,
  describedBy,
  type FieldMessage,
} from "../components/controls";
import { ConfirmDialog, Dialog, useToast } from "../components/overlays";
import { GROUPS, OPTIONS, changedCount, isHalfWidth, optionsByGroup, platformBadge, type GroupId, type OptionDef } from "../lib/options";
import { useStore } from "../lib/store";
import { suggestName } from "../lib/format";
import { checkInput, normalizeWebUrl } from "../lib/validation";
import {
  APP_FILE_FILTER,
  DEFAULT_OPTIONS,
  errorMessage,
  isBackendError,
  type AppInput,
  type AppOptions,
  type ExtensionInfo,
  type FieldIssue,
  type OS,
  type SiteIcon,
} from "../lib/types";

const EMPTY: AppInput = {
  name: "",
  source: "web",
  url: "",
  icon: null,
  iconOrigin: null,
  options: DEFAULT_OPTIONS,
  customCss: "",
  customJs: "",
};
const ICON_FILTER = [{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp", "svg", "ico", "icns"] }];

/** The host of a web address, without "www.", or null if it isn't one. */
function hostOf(raw: string): string | null {
  const n = normalizeWebUrl(raw);
  if (!("url" in n)) return null;
  const host = new URL(n.url).hostname;
  // "tweakers" while typing "tweakers.net" isn't an address yet.
  if (!host.includes(".") && !host.includes(":") && host !== "localhost") return null;
  return host.replace(/^www[.]/, "");
}

/** The site icon lookup for the address in the form. */
type SiteIconState =
  | { status: "idle" }
  | { status: "loading"; host: string }
  | { status: "found"; host: string; size: number | null }
  | { status: "none"; host: string };

/** Which group a field belongs to, so errors can open it. */
function groupOf(field: string): GroupId | null {
  if (field === "customCss" || field === "customJs") return "content";
  return OPTIONS.find((o) => o.key === field)?.group ?? null;
}

/** What an imported file turns on that deserves a second look: its custom
 *  JavaScript, a proxy, and every option that carries a risk. */
function importRisks(input: AppInput): string[] {
  const risks: string[] = [];
  if (input.customJs.trim()) risks.push("It adds JavaScript that runs on every page the app opens. Read it under Custom CSS and JavaScript.");
  if (input.options.proxyUrl.trim()) risks.push(`It sends everything the app loads through a proxy: ${input.options.proxyUrl.trim()}.`);
  for (const o of OPTIONS) {
    if (o.risk && input.options[o.key] === true) risks.push(`${o.label} is on. ${o.risk}`);
  }
  return risks;
}

/** The form as text to compare, without an icon the site lookup chose: that
 *  is no change of the user's. */
function comparable(input: AppInput): string {
  return JSON.stringify(input.iconOrigin === "site" ? { ...input, icon: null, iconOrigin: null } : input);
}

export function AppEditorDialog() {
  const { editor, openEditor, editorDirty, snapshot, createApp, updateApp, backend } = useStore();
  const os = snapshot.platform.os;
  const editing = editor?.mode === "edit" ? snapshot.apps.find((a) => a.id === editor.id) ?? null : null;
  const imported = editor?.mode === "create" ? editor.imported ?? null : null;
  const toast = useToast();
  /** A `.nativy` file someone shared fills the form in, to review. */
  const importFile = async () => {
    const path = await backend.pickFile(APP_FILE_FILTER, "Import an app");
    if (!path) return;
    try {
      const input = await backend.importAppFile(path);
      openEditor({ mode: "create", imported: { input, file: path.split(/[\\/]/).pop() ?? path } });
    } catch (e) {
      toast({ tone: "error", title: "Could not import the file", text: errorMessage(e) });
    }
  };
  const risks = useMemo(() => (imported ? importRisks(imported.input) : []), [imported]);
  const open = editor !== null;

  const [form, setForm] = useState<AppInput>(EMPTY);
  const [nameTouched, setNameTouched] = useState(false);
  const [touched, setTouched] = useState<Set<string>>(new Set());
  const [submitted, setSubmitted] = useState(false);
  const [serverIssues, setServerIssues] = useState<FieldIssue[]>([]);
  const [expanded, setExpanded] = useState<Set<GroupId>>(new Set());
  const [advanced, setAdvanced] = useState<Set<GroupId>>(new Set());
  const [iconPreview, setIconPreview] = useState<string | null>(null);
  const [siteIcon, setSiteIcon] = useState<SiteIconState>({ status: "idle" });
  const siteIconRequest = useRef(0);
  // The last lookup, so saving can wait for one that is still running.
  const siteIconLookup = useRef<{ host: string; result: Promise<SiteIcon | null> } | null>(null);
  const [buildNow, setBuildNow] = useState(true);
  const [saving, setSaving] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);
  const bodyRef = useRef<HTMLFormElement>(null);
  // What the dialog opened with, to tell whether it holds changes.
  const startedWith = useRef("");

  // Reset whenever the dialog opens.
  useEffect(() => {
    if (!open) return;
    const initial: AppInput = editing
      ? {
          name: editing.name,
          source: editing.source,
          url: editing.url,
          icon: editing.icon,
          iconOrigin: editing.iconOrigin ?? (editing.icon ? "file" : null),
          options: { ...DEFAULT_OPTIONS, ...editing.options },
          customCss: editing.customCss,
          customJs: editing.customJs,
        }
      : imported
        ? { ...imported.input, options: { ...DEFAULT_OPTIONS, ...imported.input.options } }
        : { ...EMPTY, options: { ...DEFAULT_OPTIONS } };
    setForm(initial);
    startedWith.current = comparable(initial);
    setNameTouched(Boolean(editing || imported));
    setTouched(new Set());
    setSubmitted(false);
    setServerIssues([]);
    setExpanded(new Set());
    setAdvanced(new Set());
    setFormError(null);
    setIconPreview(editing?.icon ? backend.iconUrl(editing.icon) || null : null);
    // An imported icon is not in the icon store yet: read it for the preview.
    if (imported?.input.icon) void backend.readIconPreview(imported.input.icon).then(setIconPreview, () => setIconPreview(null));
    siteIconRequest.current++;
    const host = editing ? hostOf(editing.url) : null;
    setSiteIcon(editing?.iconOrigin === "site" && host ? { status: "found", host, size: null } : { status: "idle" });
  }, [open, editing?.id, imported]); // eslint-disable-line react-hooks/exhaustive-deps

  // A double-clicked .nativy file asks first when this holds changes (OpenedFileDialog).
  useEffect(() => {
    editorDirty.current = open && comparable(form) !== startedWith.current;
  }, [open, form, editorDirty]);

  // Without an image of its own, a web app gets the site's own icon. Look it
  // up once the address settles; a new host means a new lookup.
  const siteIconsOn = snapshot.settings.siteIcons;
  const wantsSiteIcon = open && siteIconsOn && form.source === "web" && form.iconOrigin !== "file" && form.iconOrigin !== "monogram";
  const urlHost = form.source === "web" ? hostOf(form.url) : null;
  useEffect(() => {
    if (!wantsSiteIcon || !urlHost) {
      siteIconRequest.current++;
      if (siteIcon.status !== "idle") setSiteIcon({ status: "idle" });
      if (form.iconOrigin === "site") dropSiteIcon();
      return;
    }
    if (siteIcon.status !== "idle" && siteIcon.host === urlHost) return;
    const request = ++siteIconRequest.current;
    const timer = setTimeout(() => {
      setSiteIcon({ status: "loading", host: urlHost });
      const result = backend.fetchSiteIcon(form.url).catch(() => null);
      siteIconLookup.current = { host: urlHost, result };
      void result.then(async (found) => {
        const preview = found ? await backend.readIconPreview(found.path).catch(() => null) : null;
        if (request !== siteIconRequest.current) return;
        if (found && preview) {
          setForm((f) => ({ ...f, icon: found.path, iconOrigin: "site" }));
          setIconPreview(preview);
          setSiteIcon({ status: "found", host: urlHost, size: found.size });
        } else {
          dropSiteIcon();
          setSiteIcon({ status: "none", host: urlHost });
        }
      });
    }, 600);
    return () => clearTimeout(timer);
  }, [wantsSiteIcon, urlHost]); // eslint-disable-line react-hooks/exhaustive-deps

  const localIssues = useMemo(() => checkInput(form, os, snapshot.apps, editing?.id ?? null), [form, os, snapshot.apps, editing?.id]);
  // Server issues cover file checks; drop them once the field changes.
  const issues = useMemo(() => {
    const local = new Set(localIssues.map((i) => `${i.field}|${i.message}`));
    return [...localIssues, ...serverIssues.filter((i) => !local.has(`${i.field}|${i.message}`))];
  }, [localIssues, serverIssues]);

  const messagesFor = (field: string): FieldMessage[] =>
    issues
      .filter((i) => i.field === field && (i.severity === "warning" || submitted || touched.has(field)))
      .map((i) => ({ severity: i.severity, message: i.message }));

  const touch = (field: string) => setTouched((t) => (t.has(field) ? t : new Set(t).add(field)));
  const setField = <K extends keyof AppInput>(key: K, value: AppInput[K]) => {
    setForm((f) => ({ ...f, [key]: value }));
    setServerIssues((s) => s.filter((i) => i.field !== key));
  };
  const setOption = <K extends keyof AppOptions>(key: K, value: AppOptions[K]) => {
    setForm((f) => ({ ...f, options: { ...f.options, [key]: value } }));
    setServerIssues((s) => s.filter((i) => i.field !== key));
    touch(key);
  };

  const close = () => openEditor(null);

  const pickIcon = async () => {
    const path = await backend.pickFile(ICON_FILTER, "Choose an icon");
    if (!path) return;
    try {
      setIconPreview(await backend.readIconPreview(path));
    } catch (e) {
      setIconPreview(null);
      setServerIssues((s) => [...s, { field: "icon", message: errorMessage(e), severity: "error" }]);
    }
    siteIconRequest.current++;
    setForm((f) => ({ ...f, icon: path, iconOrigin: "file" }));
  };
  /** Back to no icon; the lookup above runs again if site icons apply. */
  function dropSiteIcon(origin: AppInput["iconOrigin"] = null) {
    setForm((f) => ({ ...f, icon: null, iconOrigin: origin }));
    setIconPreview(null);
    setServerIssues((s) => s.filter((i) => i.field !== "icon"));
  }
  const iconNote = (() => {
    if (form.iconOrigin === "file") return "PNG, JPG, WebP, SVG, ICO or ICNS.";
    if (form.iconOrigin === "site" && siteIcon.status === "found") {
      const size = siteIcon.size ? `, ${siteIcon.size} × ${siteIcon.size}` : "";
      const soft = siteIcon.size !== null && siteIcon.size < 64 ? ". It is small, so it may look soft" : "";
      return `The icon of ${siteIcon.host}${size}${soft}.`;
    }
    if (form.iconOrigin === "site") return "The site's own icon.";
    if (siteIcon.status === "loading") return `Looking for the icon of ${siteIcon.host}…`;
    if (siteIcon.status === "none") return `${siteIcon.host} doesn't offer a usable icon, so the app gets this monogram.`;
    return "Without an image, the app gets this monogram.";
  })();

  const submit = async () => {
    setSubmitted(true);
    setFormError(null);
    const errors = localIssues.filter((i) => i.severity === "error");
    if (errors.length) {
      revealErrors(errors);
      return;
    }
    setSaving(true);
    try {
      // Saved before the icon lookup finished, or began: finish it first,
      // so the app keeps the site's icon instead of the monogram.
      let input = form;
      if (wantsSiteIcon && urlHost && !form.icon) {
        const lookup = siteIconLookup.current;
        const found = await (lookup?.host === urlHost ? lookup.result : backend.fetchSiteIcon(form.url).catch(() => null));
        if (found) input = { ...form, icon: found.path, iconOrigin: "site" };
      }
      if (editing) await updateApp(editing.id, input);
      else await createApp(input, buildNow);
      close();
    } catch (e) {
      if (isBackendError(e) && e.issues?.length) {
        setServerIssues(e.issues);
        revealErrors(e.issues.filter((i) => i.severity === "error"));
      } else setFormError(errorMessage(e));
    } finally {
      setSaving(false);
    }
  };

  const revealErrors = (errors: FieldIssue[]) => {
    const groups = errors.map((e) => groupOf(e.field)).filter((g): g is GroupId => g !== null);
    if (groups.length) setExpanded((x) => new Set([...x, ...groups]));
    const advancedKeys = errors.map((e) => OPTIONS.find((o) => o.key === e.field)).filter((o) => o?.advanced);
    if (advancedKeys.length) setAdvanced((x) => new Set([...x, ...advancedKeys.map((o) => o!.group)]));
    requestAnimationFrame(() => {
      const first = bodyRef.current?.querySelector<HTMLElement>("[aria-invalid=true]");
      first?.focus();
      first?.scrollIntoView({ block: "center" });
    });
  };

  const errorCount = issues.filter((i) => i.severity === "error").length;

  return (
    <Dialog
      open={open}
      onClose={close}
      wide
      title={editing ? `Edit ${editing.name}` : imported ? `Import ${imported.input.name || "an app"}` : "New application"}
      description={
        editing
          ? "Changes apply the next time you build."
          : imported
            ? "Check the settings from the file, then create the app. Nothing is made until you do."
            : "Enter a website and a name. Everything else is optional."
      }
      initialFocus="#app-url"
      headerActions={
        !editing && (
          <Button variant="ghost" size="sm" icon={<FileDown size={14} />} onClick={() => void importFile()}>
            Import…
          </Button>
        )
      }
      footer={
        <>
          <div className="dialog__footer-left">
            {!editing && <Checkbox checked={buildNow} onChange={setBuildNow} label="Build right away" />}
            {formError && (
              <p className="field__message field__message--error" role="alert">
                {formError}
              </p>
            )}
            {submitted && errorCount > 0 && !formError && (
              <p className="field__message field__message--error" role="alert">
                {errorCount === 1 ? "One field needs attention." : `${errorCount} fields need attention.`}
              </p>
            )}
          </div>
          <Button variant="ghost" onClick={close}>
            Cancel
          </Button>
          <Button variant="primary" loading={saving} onClick={() => void submit()}>
            {editing ? "Save changes" : "Create application"}
          </Button>
        </>
      }
    >
      <form
        ref={bodyRef}
        className="stack stack--lg"
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
        noValidate
      >
        {imported && (
          <Callout tone={risks.length ? "warning" : "info"} icon={risks.length ? <ShieldAlert size={16} /> : <FileDown size={16} />} title={`From ${imported.file}`}>
            {risks.length ? (
              <>
                <p>Only keep these if you trust whoever sent the file:</p>
                <ul className="callout__list">
                  {risks.map((r) => (
                    <li key={r}>{r}</li>
                  ))}
                </ul>
              </>
            ) : (
              <p>Extensions, extra files and the download folder don't come along: they live on the sender's computer.</p>
            )}
          </Callout>
        )}
        <div className="stack">
          <SegmentedControl
            label="Source"
            value={form.source}
            onChange={(v) => {
              setField("source", v);
              setField("url", "");
            }}
            options={[
              { value: "web", label: "Website", icon: <Globe size={14} aria-hidden /> },
              { value: "local", label: "Local HTML", icon: <File size={14} aria-hidden /> },
            ]}
          />

          {form.source === "web" ? (
            <Field label="Website URL" htmlFor="app-url" messages={messagesFor("url")}>
              <Input
                id="app-url"
                placeholder="https://example.com"
                value={form.url}
                inputMode="url"
                autoComplete="off"
                {...describedBy("app-url", false, messagesFor("url"))}
                onChange={(e) => {
                  setField("url", e.target.value);
                  if (!nameTouched) setForm((f) => ({ ...f, url: e.target.value, name: suggestName(e.target.value) }));
                }}
                onBlur={() => touch("url")}
              />
            </Field>
          ) : (
            <Field
              label="HTML file or folder"
              htmlFor="app-url"
              help="A single .html file, or a folder that contains index.html."
              messages={messagesFor("url")}
            >
              <div className="input-row">
                <Input
                  id="app-url"
                  mono
                  placeholder={os === "windows" ? "C:\\path\\to\\index.html" : "/path/to/index.html"}
                  value={form.url}
                  {...describedBy("app-url", true, messagesFor("url"))}
                  onChange={(e) => setField("url", e.target.value)}
                  onBlur={() => touch("url")}
                />
                <Button
                  icon={<File size={15} />}
                  onClick={async () => {
                    const p = await backend.pickFile([{ name: "HTML", extensions: ["html", "htm"] }], "Choose an HTML file");
                    if (p) {
                      setField("url", p);
                      touch("url");
                    }
                  }}
                >
                  File…
                </Button>
                <Button
                  icon={<Folder size={15} />}
                  onClick={async () => {
                    const p = await backend.pickFolder("Choose a folder with index.html");
                    if (p) {
                      setField("url", p);
                      touch("url");
                    }
                  }}
                >
                  Folder…
                </Button>
              </div>
              {/\.html?$/i.test(form.url.trim()) && (
                <Checkbox
                  checked={form.options.useLocalFile}
                  onChange={(v) => setOption("useLocalFile", v)}
                  label="Include the file's folder"
                  description="Needed when the page loads images, styles or scripts that sit next to it."
                />
              )}
            </Field>
          )}

          <div className="grid-2">
            <Field
              label="Application name"
              htmlFor="app-name"
              help="Letters, numbers, spaces, dots and dashes."
              messages={messagesFor("name")}
            >
              <Input
                id="app-name"
                placeholder="My App"
                value={form.name}
                maxLength={64}
                {...describedBy("app-name", true, messagesFor("name"))}
                onChange={(e) => {
                  setNameTouched(true);
                  setField("name", e.target.value);
                }}
                onBlur={() => touch("name")}
              />
            </Field>

            <div className="field">
              <span className="field__label" id="app-icon-label">
                Icon
              </span>
              <div className="icon-picker">
                <span className={siteIcon.status === "loading" ? "icon-picker__preview is-loading" : "icon-picker__preview"}>
                  <AppIcon app={{ name: form.name || "?" }} src={iconPreview} size="lg" />
                </span>
                <div className="stack stack--sm" style={{ gap: 6 }}>
                  <div className="row">
                    <Button size="sm" icon={<ImagePlus size={14} />} onClick={() => void pickIcon()} aria-describedby="app-icon-label">
                      {form.iconOrigin === "file" ? "Change…" : "Choose image…"}
                    </Button>
                    {form.iconOrigin === "file" && (
                      <Button size="sm" variant="ghost" onClick={() => dropSiteIcon()}>
                        Remove
                      </Button>
                    )}
                    {form.iconOrigin === "site" && (
                      <Button size="sm" variant="ghost" onClick={() => dropSiteIcon("monogram")}>
                        Use monogram
                      </Button>
                    )}
                    {form.iconOrigin === "monogram" && siteIconsOn && form.source === "web" && (
                      <Button
                        size="sm"
                        variant="ghost"
                        onClick={() => {
                          setSiteIcon({ status: "idle" });
                          dropSiteIcon();
                        }}
                      >
                        Use site icon
                      </Button>
                    )}
                  </div>
                  <p className="field__help" aria-live="polite">
                    {iconNote}
                  </p>
                </div>
              </div>
              <FieldMessages messages={messagesFor("icon")} />
              {form.source === "web" && form.iconOrigin !== "file" && (
                <p className="field__help">
                  {siteIconsOn
                    ? "Nativy asks the site itself for its icon, never a logo service."
                    : "Site icons are turned off in Settings."}
                </p>
              )}
            </div>
          </div>
        </div>

        <div>
          <div className="row" style={{ marginBottom: 8 }}>
            <h3 style={{ fontSize: "var(--text-sm)" }} className="grow">
              Customize
            </h3>
            <span className="small subtle">Optional. Defaults work for most sites.</span>
          </div>
          {GROUPS.map((g) => {
            const isOpen = expanded.has(g.id);
            const changed = changedCount(g.id, form.options, DEFAULT_OPTIONS) + (g.id === "content" ? Number(!!form.customCss) + Number(!!form.customJs) : 0);
            const groupErrors = issues.filter((i) => i.severity === "error" && groupOf(i.field) === g.id && (submitted || touched.has(i.field))).length;
            const defs = optionsByGroup(g.id);
            const basic = defs.filter((d) => !d.advanced);
            const adv = defs.filter((d) => d.advanced);
            const showAdv = advanced.has(g.id);
            return (
              <div className="disclosure" key={g.id}>
                <button
                  type="button"
                  className="disclosure__summary"
                  aria-expanded={isOpen}
                  aria-controls={`group-${g.id}`}
                  onClick={() =>
                    setExpanded((x) => {
                      const n = new Set(x);
                      if (n.has(g.id)) n.delete(g.id);
                      else n.add(g.id);
                      return n;
                    })
                  }
                >
                  <ChevronRight size={16} className="disclosure__chevron" aria-hidden />
                  <span className="grow">
                    <span className="disclosure__title">{g.title}</span>{" "}
                    <span className="disclosure__desc">{g.description}</span>
                  </span>
                  {groupErrors > 0 && <Badge tone="danger">{groupErrors === 1 ? "1 error" : `${groupErrors} errors`}</Badge>}
                  {changed > 0 && <Badge tone="primary">{changed} changed</Badge>}
                </button>
                {isOpen && (
                  <div className="disclosure__body" id={`group-${g.id}`}>
                    {g.id === "content" && (
                      <ContentEditor form={form} setField={setField} messagesFor={messagesFor} />
                    )}
                    {basic.map((def) => (
                      <div key={def.key} className={isHalfWidth(def) ? "opt opt--half" : "opt"}>
                        <OptionControl def={def} os={os} options={form.options} setOption={setOption} messages={messagesFor(def.key)} onBlur={() => touch(def.key)} backend={backend} />
                      </div>
                    ))}
                    {adv.length > 0 && (
                      <>
                        <Button
                          size="sm"
                          variant="ghost"
                          style={{ alignSelf: "flex-start", marginLeft: -12 }}
                          aria-expanded={showAdv}
                          icon={<ChevronRight size={14} style={{ transform: showAdv ? "rotate(90deg)" : undefined, transition: "transform var(--dur-hover)" }} />}
                          onClick={() =>
                            setAdvanced((x) => {
                              const n = new Set(x);
                              if (n.has(g.id)) n.delete(g.id);
                              else n.add(g.id);
                              return n;
                            })
                          }
                        >
                          {showAdv ? "Hide advanced options" : `Advanced options (${adv.length})`}
                        </Button>
                        {showAdv &&
                          adv.map((def) => (
                            <div key={def.key} className={isHalfWidth(def) ? "opt opt--half" : "opt"}>
                              <OptionControl def={def} os={os} options={form.options} setOption={setOption} messages={messagesFor(def.key)} onBlur={() => touch(def.key)} backend={backend} />
                            </div>
                          ))}
                      </>
                    )}
                  </div>
                )}
              </div>
            );
          })}
        </div>
        <button type="submit" hidden />
      </form>
    </Dialog>
  );
}

function ContentEditor({
  form,
  setField,
  messagesFor,
}: {
  form: AppInput;
  setField: <K extends keyof AppInput>(key: K, value: AppInput[K]) => void;
  messagesFor: (field: string) => FieldMessage[];
}) {
  return (
    <>
      <Callout tone="info" icon={<Info size={15} />}>
        To block ads, trackers and cookie notices, turn on Content blocking. Hide anything else on a page with CSS below.
      </Callout>
      <Field
        label="Custom CSS"
        htmlFor="custom-css"
        help="Applied to every page the app opens, before it first appears, even on sites that forbid inline styles. @import rules load only where the site's security policy allows their address."
        messages={messagesFor("customCss")}
      >
        <Textarea
          id="custom-css"
          mono
          rows={5}
          placeholder={".promo-banner,\n#cookie-notice { display: none !important; }"}
          value={form.customCss}
          {...describedBy("custom-css", true, messagesFor("customCss"))}
          onChange={(e) => setField("customCss", e.target.value)}
        />
      </Field>
      <Field
        label="Custom JavaScript"
        htmlFor="custom-js"
        help="Runs once each page has loaded (or as it starts, with Run custom JavaScript early), on every site the app visits, including sign-in pages."
        messages={messagesFor("customJs")}
      >
        <Textarea
          id="custom-js"
          mono
          rows={5}
          placeholder={"document.addEventListener('keydown', (e) => { /* … */ });"}
          value={form.customJs}
          {...describedBy("custom-js", true, messagesFor("customJs"))}
          onChange={(e) => setField("customJs", e.target.value)}
        />
      </Field>
      <p className="field__help row" style={{ alignItems: "flex-start" }}>
        <ShieldAlert size={13} style={{ flex: "none", marginTop: 2 }} aria-hidden />
        <span>
          Code that mentions <code>__TAURI__</code> gives every page the app opens access to the app's native functions.
        </span>
      </p>
    </>
  );
}

function OptionControl({
  def,
  os,
  options,
  setOption,
  messages,
  onBlur,
  backend,
}: {
  def: OptionDef;
  os: OS;
  options: AppOptions;
  setOption: <K extends keyof AppOptions>(key: K, value: AppOptions[K]) => void;
  messages: FieldMessage[];
  onBlur: () => void;
  backend: ReturnType<typeof useStore>["backend"];
}) {
  const id = `opt-${def.key}`;
  const unsupported = def.platforms !== undefined && !def.platforms.includes(os);
  const blocked = def.disabledWhen?.(options) ?? null;
  const badgeText = platformBadge(def.platforms);
  const badge = badgeText ? <Badge tone={unsupported ? "neutral" : "info"}>{badgeText}</Badge> : null;
  const help = (
    <>
      {def.help}
      {unsupported && <> No effect when building on this computer.</>}
      {blocked && <> {blocked}</>}
    </>
  );
  const hasHelp = Boolean(def.help || unsupported || blocked);
  const disabled = unsupported || Boolean(blocked);
  const value = options[def.key];

  const risk =
    def.risk && value === true ? (
      <div className="option-risk">
        <Callout tone="warning" icon={<ShieldAlert size={15} />}>
          {def.risk}
        </Callout>
      </div>
    ) : null;

  switch (def.kind) {
    case "bool":
      return (
        <div className="option-row">
          <SwitchRow
            id={id}
            checked={Boolean(value)}
            onChange={(v) => setOption(def.key, v as never)}
            label={def.label}
            badge={badge}
            description={hasHelp ? help : undefined}
            disabled={disabled}
          />
          {risk}
          {messages.length > 0 && (
            <div style={{ marginLeft: 46 }}>
              <FieldMessages messages={messages} />
            </div>
          )}
        </div>
      );
    case "tri":
      return (
        <Field label={def.label} htmlFor={id} help={hasHelp ? help : undefined} badge={badge} messages={messages}>
          <Select
            id={id}
            value={value === null ? "" : String(value)}
            disabled={disabled}
            {...describedBy(id, hasHelp, messages)}
            onChange={(e) => setOption(def.key, (e.target.value === "" ? null : e.target.value === "true") as never)}
            options={[
              { value: "", label: def.defaultLabel(os) },
              { value: "true", label: def.trueLabel },
              { value: "false", label: def.falseLabel },
            ]}
          />
        </Field>
      );
    case "number":
      return (
        <Field label={def.label} htmlFor={id} help={hasHelp ? help : undefined} badge={badge} messages={messages}>
          <div className="input-group input-group--suffix">
            <Input
              id={id}
              type="number"
              min={def.min}
              max={def.max}
              step={def.step ?? 1}
              value={String(value)}
              placeholder={def.zeroLabel}
              disabled={disabled}
              {...describedBy(id, hasHelp, messages)}
              onChange={(e) => setOption(def.key, (e.target.value === "" ? 0 : Math.round(Number(e.target.value))) as never)}
              onBlur={onBlur}
            />
            {def.unit && <span className="input-group__suffix">{def.unit}</span>}
          </div>
        </Field>
      );
    case "text":
      return (
        <Field label={def.label} htmlFor={id} help={hasHelp ? help : undefined} badge={badge} messages={messages}>
          <Input
            id={id}
            mono={def.mono}
            value={String(value)}
            placeholder={def.placeholder}
            disabled={disabled}
            {...describedBy(id, hasHelp, messages)}
            onChange={(e) => setOption(def.key, e.target.value as never)}
            onBlur={onBlur}
          />
        </Field>
      );
    case "select":
      return (
        <Field label={def.label} htmlFor={id} help={hasHelp ? help : undefined} badge={badge} messages={messages}>
          <Select
            id={id}
            value={String(value)}
            disabled={disabled}
            {...describedBy(id, hasHelp, messages)}
            onChange={(e) => setOption(def.key, e.target.value as never)}
            options={def.choices(os)}
          />
        </Field>
      );
    case "folder":
      return (
        <Field label={def.label} htmlFor={id} help={hasHelp ? help : undefined} badge={badge} messages={messages}>
          <div className="input-row">
            <Input
              id={id}
              mono
              value={String(value)}
              placeholder={def.placeholder}
              disabled={disabled}
              {...describedBy(id, hasHelp, messages)}
              onChange={(e) => setOption(def.key, e.target.value as never)}
              onBlur={onBlur}
            />
            <Button
              icon={<Folder size={15} />}
              disabled={disabled}
              onClick={async () => {
                const p = await backend.pickFolder(`Choose: ${def.label}`);
                if (p) setOption(def.key, p as never);
              }}
            >
              Browse…
            </Button>
          </div>
        </Field>
      );
    case "extensions":
      return (
        <ExtensionsField
          label={def.label}
          help={def.help}
          badge={badge}
          disabled={disabled}
          unsupported={unsupported}
          paths={value as string[]}
          onChange={(paths) => setOption(def.key, paths as never)}
          messages={messages}
          backend={backend}
        />
      );
    case "files": {
      const files = value as string[];
      return (
        <div className="field">
          <div className="field__label-row">
            <span className="field__label">{def.label}</span>
            {badge}
          </div>
          {files.length > 0 && (
            <div className="path-list">
              {files.map((f) => (
                <div className="path-list__item" key={f}>
                  <span className="grow truncate selectable" title={f}>
                    {f}
                  </span>
                  <button
                    type="button"
                    className="icon-btn icon-btn--sm"
                    aria-label={`Remove ${f}`}
                    onClick={() => setOption(def.key, files.filter((x) => x !== f) as never)}
                  >
                    <X size={14} />
                  </button>
                </div>
              ))}
            </div>
          )}
          <div>
            <Button
              size="sm"
              icon={<Plus size={14} />}
              onClick={async () => {
                const picked = await backend.pickFiles([{ name: "CSS or JavaScript", extensions: def.extensions }], "Add CSS or JS files");
                if (picked.length) setOption(def.key, [...new Set([...files, ...picked])] as never);
              }}
            >
              Add files…
            </Button>
          </div>
          {def.help && <p className="field__help">{def.help}</p>}
          <FieldMessages messages={messages} />
        </div>
      );
    }
  }
}

/** Unpacked extensions: each is read from its manifest and added only once
 *  the owner has seen what it may do, since the app grants all of it. */
function ExtensionsField({
  label,
  help,
  badge,
  disabled,
  unsupported,
  paths,
  onChange,
  messages,
  backend,
}: {
  label: string;
  help?: string;
  badge: ReactNode;
  disabled: boolean;
  unsupported: boolean;
  paths: string[];
  onChange: (paths: string[]) => void;
  messages: FieldMessage[];
  backend: ReturnType<typeof useStore>["backend"];
}) {
  const [infos, setInfos] = useState<Record<string, ExtensionInfo | string>>({});
  const [pending, setPending] = useState<ExtensionInfo | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    for (const path of paths) {
      if (infos[path] !== undefined) continue;
      void backend
        .readExtension(path)
        .then((info) => setInfos((all) => ({ ...all, [path]: info })))
        .catch((e) => setInfos((all) => ({ ...all, [path]: errorMessage(e) })));
    }
  }, [paths, backend]); // eslint-disable-line react-hooks/exhaustive-deps

  const add = async () => {
    setError(null);
    const folder = await backend.pickFolder("Choose an unpacked extension's folder");
    if (!folder) return;
    if (paths.includes(folder)) return setError("That extension is already added.");
    try {
      setPending(await backend.readExtension(folder));
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  return (
    <div className="field">
      <div className="field__label-row">
        <span className="field__label">{label}</span>
        {badge}
      </div>
      {paths.length > 0 && (
        <div className="path-list">
          {paths.map((path) => {
            const info = infos[path];
            return (
              <div className="path-list__item path-list__item--plain" key={path}>
                <Puzzle size={14} className="subtle" aria-hidden />
                <span className="grow truncate" title={path}>
                  {typeof info === "object" ? (
                    <>
                      {info.name} <span className="muted">{info.version}</span>
                    </>
                  ) : typeof info === "string" ? (
                    <span className="text-danger">{path}: {info}</span>
                  ) : (
                    <span className="mono">{path}</span>
                  )}
                </span>
                <button
                  type="button"
                  className="icon-btn icon-btn--sm"
                  aria-label={`Remove ${typeof info === "object" ? info.name : path}`}
                  onClick={() => onChange(paths.filter((p) => p !== path))}
                >
                  <X size={14} />
                </button>
              </div>
            );
          })}
        </div>
      )}
      <div>
        <Button size="sm" icon={<Plus size={14} />} disabled={disabled} onClick={() => void add()}>
          Add extension…
        </Button>
      </div>
      {error && <p className="field__message field__message--error" role="alert">{error}</p>}
      {(help || unsupported) && (
        <p className="field__help">
          {help}
          {unsupported && <> No effect when building on this computer.</>}
        </p>
      )}
      <FieldMessages messages={messages} />
      <ConfirmDialog
        open={pending !== null}
        title={pending ? `Add ${pending.name}?` : ""}
        confirmLabel="Add extension"
        onClose={() => setPending(null)}
        onConfirm={() => {
          if (!pending) return;
          setInfos((all) => ({ ...all, [pending.path]: pending }));
          onChange([...paths, pending.path]);
          setPending(null);
        }}
      >
        {pending && (
          <div className="stack stack--sm">
            <p className="muted">
              {pending.name} {pending.version}
              {pending.description && <> · {pending.description}</>}
            </p>
            <div>
              <p style={{ fontWeight: 500 }}>It can read and change everything on</p>
              {pending.sites.length ? (
                <ul className="bullets">
                  {pending.sites.map((s) => (
                    <li key={s}>{s}</li>
                  ))}
                </ul>
              ) : (
                <p className="muted">No site.</p>
              )}
            </div>
            {pending.permissions.length > 0 && (
              <div>
                <p style={{ fontWeight: 500 }}>It may also</p>
                <ul className="bullets">
                  {pending.permissions.map((p) => (
                    <li key={p}>{p}</li>
                  ))}
                </ul>
              </div>
            )}
            <p className="small muted">The app gives the extension all of this without asking again. Add only extensions you trust.</p>
          </div>
        )}
      </ConfirmDialog>
    </div>
  );
}
