import { ExternalLink } from "lucide-react";
import lockupLight from "../assets/brand/nativy-lockup-light.svg";
import lockupDark from "../assets/brand/nativy-lockup-dark.svg";
import { Button, Card } from "../components/controls";
import { useStore } from "../lib/store";
import { PLATFORM_LIMITS } from "../lib/options";
import { ShortcutHint } from "../components/app";
import { modKey } from "../lib/format";

export function AboutView() {
  const { snapshot, backend } = useStore();
  const mod = modKey(snapshot.platform.os);
  const link = (url: string, label: string) => (
    <Button size="sm" variant="ghost" icon={<ExternalLink size={14} />} onClick={() => void backend.openUrl(url).catch(() => {})}>
      {label}
    </Button>
  );

  return (
    <div className="page">
      <div className="about-hero">
        <img className="only-light" src={lockupLight} alt="nativy" />
        <img className="only-dark" src={lockupDark} alt="nativy" />
        <p className="muted">From web to native. Version {snapshot.version}.</p>
      </div>

      <div className="stack">
        <Card title="Built on pake-cli">
          <div className="stack stack--sm small">
            <p>
              Nativy builds every app with the open-source <strong>pake-cli</strong> {snapshot.pakeVersion} (GPL-3.0), which it runs as a separate,
              unmodified program. Apps it produces fall under pake-cli's output exception, so you choose their licence. Nativy is not affiliated
              with or endorsed by the Pake project.
            </p>
            <p className="muted">
              Ad removal is limited to Pake's built-in site styles (promoted posts on X, YouTube's banner ad) and the CSS or JavaScript you add.
              There is no network-level ad or tracker blocking.
            </p>
            <div className="row row--wrap" style={{ marginLeft: -12 }}>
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
