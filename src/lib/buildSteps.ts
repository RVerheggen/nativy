// What making an app from the runtime did, read from Nativy's own lines in
// its log (builder.rs, runtimeapp.rs, macapp.rs, appdata.rs write them as
// `[nativy] <Topic>: <detail>`). The details view shows these as a short
// list of steps instead of the log, which stays one click away. Lines from
// other topics, and from pake-cli, are left out.

export type StepTone = "ok" | "warning" | "error";

export interface BuildStep {
  label: string;
  detail: string;
  tone: StepTone;
}

const TOPICS: [RegExp, string][] = [
  [/^Icon: /, "Icon"],
  [/^Address: /, "Address"],
  [/^Pages: /, "Pages"],
  [/^Start menu: /, "Start menu"],
  [/^Installed: /, "Installed"],
  [/^Menu entry: /, "Menu entry"],
  [/^Signing(: | as )/, "Signing"],
  [/^Logins: /, "Sign-ins"],
  [/^At sign-in: /, "At sign-in"],
  [/^Extensions: /, "Extensions"],
  [/^Output: /, "App"],
  [/^Could not make the app: /, "Not made"],
];

// Details that say something went another way than asked.
const SETBACK = /could not|none found|keeps Nativy's icon|signed ad hoc|sign in again/i;

function sentence(text: string): string {
  const trimmed = text.trim();
  return trimmed.charAt(0).toUpperCase() + trimmed.slice(1);
}

function step(line: string): BuildStep | null {
  const match = /^\[nativy\] (.*)$/.exec(line.trim());
  if (!match) return null;
  const text = match[1] ?? "";
  for (const [topic, label] of TOPICS) {
    const found = topic.exec(text);
    if (!found) continue;
    const rest = text.slice(found[0].length);
    if (label === "Not made") return { label, detail: sentence(rest), tone: "error" };
    if (label === "App") {
      // `<path> (binary, <bytes> bytes)`: the file and its size.
      const output = /^(.*) \((\w+), (\d+) bytes\)$/.exec(rest);
      const detail = output ? `${output[1]} · ${(Number(output[3]) / 1_048_576).toFixed(1)} MB` : rest;
      return { label, detail, tone: "ok" };
    }
    // "Signing as "Nativy" (…)" keeps its "as".
    const detail = label === "Signing" && found[1] === " as " ? `As ${rest}` : sentence(rest);
    return { label, detail, tone: SETBACK.test(rest) ? "warning" : "ok" };
  }
  return null;
}

/** The steps a runtime build's log records, in order. */
export function buildSteps(log: string): BuildStep[] {
  return log.split(/\r?\n/).flatMap((line) => step(line) ?? []);
}
