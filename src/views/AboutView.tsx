import { ExternalLink, RefreshCw } from "lucide-react";
import { Button, Card } from "../components/controls";
import { useStore } from "../lib/store";
import { PLATFORM_LIMITS } from "../lib/options";
import { ShortcutHint } from "../components/app";
import { BrandLockup } from "../components/brand";
import { modKey } from "../lib/format";
import { changelogUrl, REPO_URL } from "../lib/changelog";
import { useUpdates } from "../lib/updates";

export function AboutView() {
  const { snapshot, backend } = useStore();
  const { check, available, checkNow, openDialog } = useUpdates();
  const mod = modKey(snapshot.platform.os);
  // Apps are made from Nativy's runtime (see `madeFromRuntime`).
  const runtime = !snapshot.settings.buildWithPakeCli;
  const link = (url: string, label: string) => (
    <Button size="sm" variant="ghost" icon={<ExternalLink size={14} />} onClick={() => void backend.openUrl(url).catch(() => {})}>
      {label}
    </Button>
  );

  return (
    <div className="page">
      <div className="about-hero">
        <BrandLockup height={40} />
        <p className="muted">From web to native. Version {snapshot.version}.</p>
        <div className="row row--wrap" style={{ marginLeft: -12 }}>
          {link(backend.kind === "tauri" ? changelogUrl(snapshot.version) : `${REPO_URL}/blob/main/CHANGELOG.md`, "Release notes")}
          {available ? (
            <Button size="sm" variant="ghost" onClick={openDialog}>
              Update to {available.version}…
            </Button>
          ) : (
            <Button size="sm" variant="ghost" icon={<RefreshCw size={14} />} loading={check.phase === "checking"} onClick={() => void checkNow()}>
              {check.phase === "current" ? "Up to date. Check again" : "Check for updates"}
            </Button>
          )}
        </div>
      </div>

      <div className="stack">
        <Card title="Built on Pake">
          <div className="stack stack--sm small">
            {runtime ? (
              <>
                <p>
                  Nativy makes web apps from its own runtime, a modified version of the open-source <strong>Pake</strong> by tw93. The runtime is
                  GPL-3.0, so the apps made from it are GPL-3.0 too. For apps you use yourself that changes nothing; it matters only if you share an
                  app and want to keep its code closed. The runtime's source is in Nativy's repository.
                </p>
                <p>
                  WebAssembly apps, debug builds, and every app when <strong>Build with pake-cli</strong> is on, are built with the unmodified{" "}
                  <strong>pake-cli</strong> {snapshot.pakeVersion} instead. Its output exception lets you choose the licence of those apps. Nativy
                  is not affiliated with or endorsed by the Pake project.
                </p>
              </>
            ) : (
              <p>
                Nativy builds every app with the open-source <strong>pake-cli</strong> {snapshot.pakeVersion} (GPL-3.0), which it runs as a
                separate, unmodified program. Apps it produces fall under pake-cli's output exception, so you choose their licence. Nativy is not
                affiliated with or endorsed by the Pake project.
              </p>
            )}
            {runtime ? (
              <p className="muted">
                Content blocking uses EasyList, EasyPrivacy and EasyList China (GPL-3.0 or CC BY-SA 3.0), AdGuard's Cookie Notices filter and
                uBlock Origin's Unbreak list (GPL-3.0), matched by Brave's adblock-rust (MPL-2.0). Nativy downloads them from their publishers.
              </p>
            ) : (
              <p className="muted">
                Ad removal is limited to Pake's built-in site styles (promoted posts on X, YouTube's banner ad) and the CSS or JavaScript you add.
                There is no network-level ad or tracker blocking.
              </p>
            )}
            <div className="row row--wrap" style={{ marginLeft: -12 }}>
              {runtime && link(`${REPO_URL}/tree/main/runtime`, "Runtime source")}
              {link("https://github.com/tw93/Pake", "pake-cli source")}
              {link("https://www.npmjs.com/package/pake-cli", "npm package")}
            </div>
          </div>
        </Card>

        <Card title="Known platform limits" bodyless>
          <table className="limits">
            <thead>
              <tr>
                <th scope="col">Limitation</th>
                <th scope="col">Platforms</th>
              </tr>
            </thead>
            <tbody>
              {PLATFORM_LIMITS.map((l) => (
                <tr key={l.limit}>
                  <td>{l.limit}</td>
                  <td>{l.platforms}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </Card>

        <Card title="Keyboard">
          <dl className="kv">
            <dt>New application</dt>
            <dd>
              <ShortcutHint keys={[mod, "N"]} />
            </dd>
            <dt>Search applications</dt>
            <dd>
              <ShortcutHint keys={[mod, "F"]} />
            </dd>
            <dt>Settings</dt>
            <dd>
              <ShortcutHint keys={[mod, ","]} />
            </dd>
            <dt>Applications</dt>
            <dd>
              <ShortcutHint keys={[mod, "1"]} />
            </dd>
            <dt>Show or hide sidebar labels</dt>
            <dd>
              <ShortcutHint keys={[mod, "B"]} />
            </dd>
          </dl>
        </Card>

        <p className="small subtle">Nativy is open source under the MIT licence. Built with Tauri, React and Lucide icons; set in Geist.</p>
      </div>
    </div>
  );
}
