// A minimal Markdown renderer for changelog text from the network: "#"
// headings, "-" bullets, **bold** and `code`. It builds React elements and
// never inserts HTML, so the text cannot inject markup.

import type { ReactNode } from "react";

function inline(text: string): ReactNode[] {
  return text.split(/(\*\*[^*]+\*\*|`[^`]+`)/g).map((part, i) => {
    if (part.length > 4 && part.startsWith("**") && part.endsWith("**")) return <strong key={i}>{part.slice(2, -2)}</strong>;
    if (part.length > 2 && part.startsWith("`") && part.endsWith("`")) return <code key={i}>{part.slice(1, -1)}</code>;
    return part;
  });
}

export function Markdown({ text }: { text: string }) {
  const blocks: ReactNode[] = [];
  let items: string[] = [];
  const flush = () => {
    if (items.length)
      blocks.push(
        <ul key={blocks.length}>
          {items.map((t, i) => (
            <li key={i}>{inline(t)}</li>
          ))}
        </ul>,
      );
    items = [];
  };
  for (const line of text.split(/\r?\n/)) {
    if (!line.trim()) flush();
    else if (line.startsWith("#")) {
      flush();
      blocks.push(<h4 key={blocks.length}>{inline(line.replace(/^#+\s*/, ""))}</h4>);
    } else if (/^\s*[-*] /.test(line)) items.push(line.replace(/^\s*[-*] /, ""));
    else if (items.length && /^\s+/.test(line)) items[items.length - 1] += ` ${line.trim()}`;
    else {
      flush();
      blocks.push(<p key={blocks.length}>{inline(line.trim())}</p>);
    }
  }
  flush();
  return <div className="markdown">{blocks}</div>;
}
