// CHANGELOG.md parsing for the update dialog. Framework-free.

export interface ChangelogSection {
  version: string;
  date: string | null;
  body: string;
}

export const REPO_URL = "https://github.com/RVerheggen/nativy";
export const releaseUrl = (v: string) => `${REPO_URL}/releases/tag/v${v}`;
export const changelogUrl = (v: string) => `${REPO_URL}/blob/v${v}/CHANGELOG.md`;

/** Developer-only "### " headings, hidden from users.
 *  Keep in sync with .github/scripts/release-notes.sh. */
export const DEVELOPER_HEADINGS = ["Releases", "Development", "Internal"];

const HEADING = /^## v?(\d+(?:\.\d+)*)(?:\s+\(([^)]*)\))?\s*$/;

export function parseChangelog(markdown: string): ChangelogSection[] {
  const sections: ChangelogSection[] = [];
  let current: Omit<ChangelogSection, "body"> | null = null;
  let lines: string[] = [];
  const flush = () => {
    if (current) sections.push({ ...current, body: lines.join("\n").trim() });
    lines = [];
  };
  for (const line of markdown.split(/\r?\n/)) {
    if (line.startsWith("## ")) {
      flush();
      const m = HEADING.exec(line);
      // "## Unreleased" and other non-version headings are skipped.
      current = m ? { version: m[1]!, date: m[2] ?? null } : null;
    } else if (current) {
      lines.push(line);
    }
  }
  flush();
  return sections;
}

export function compareVersions(a: string, b: string): number {
  const pa = a.replace(/^v/, "").split(/[.-]/).map((n) => Number.parseInt(n, 10) || 0);
  const pb = b.replace(/^v/, "").split(/[.-]/).map((n) => Number.parseInt(n, 10) || 0);
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
    const d = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (d) return d;
  }
  return 0;
}

/** Drop developer-only "### " subsections. */
export function userFacing(body: string): string {
  const out: string[] = [];
  let skip = false;
  for (const line of body.split(/\r?\n/)) {
    const h = /^###\s+(.+?)\s*$/.exec(line);
    if (h) skip = DEVELOPER_HEADINGS.some((d) => d.toLowerCase() === h[1]!.toLowerCase());
    if (!skip) out.push(line);
  }
  return out.join("\n").replace(/\n{3,}/g, "\n\n").trim();
}

/** Versions after `installed` up to `available`, newest first, user-facing only. */
export function changesSince(markdown: string, installed: string, available: string): ChangelogSection[] {
  return parseChangelog(markdown)
    .filter((s) => compareVersions(s.version, installed) > 0 && compareVersions(s.version, available) <= 0)
    .map((s) => ({ ...s, body: userFacing(s.body) }))
    .filter((s) => s.body !== "")
    .sort((a, b) => compareVersions(b.version, a.version));
}
