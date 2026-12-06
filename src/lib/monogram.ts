import { iconTint } from "../components/app";

/** The light-mode tints from tokens.css (--tint-N-bg / --tint-N-fg). A built
 *  app's icon does not follow Nativy's theme, so it always uses these. */
const TINTS: [bg: string, fg: string][] = [
  ["#ffedd5", "#c2410c"],
  ["#fef3c7", "#a16207"],
  ["#dcfce7", "#15803d"],
  ["#ccfbf1", "#0f766e"],
  ["#e0f2fe", "#0369a1"],
  ["#dbeafe", "#1d4ed8"],
  ["#e2e8f0", "#334155"],
  ["#e7e5e4", "#44403c"],
];

const SIZE = 512;
const FONT = '"Geist Variable", "Inter", ui-sans-serif, system-ui, "Segoe UI", sans-serif';

/** The monogram Nativy shows for an app without an icon, as a 512 px PNG
 *  (base64, no data: prefix), so the built app looks the same. Proportions
 *  follow `.app-icon--xl`: radius 22 %, letter 42 %. */
export async function renderMonogram(name: string): Promise<string | undefined> {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = SIZE;
  const ctx = canvas.getContext("2d");
  if (!ctx) return undefined;
  const [bg, fg] = TINTS[iconTint(name)] ?? ["#e7e5e4", "#44403c"];
  const letter = [...name.trim()][0]?.toLocaleUpperCase() ?? "?";
  const font = `600 ${Math.round(SIZE * 0.42)}px ${FONT}`;
  await document.fonts.load(font, letter).catch(() => {});

  ctx.fillStyle = bg;
  ctx.beginPath();
  ctx.roundRect(0, 0, SIZE, SIZE, SIZE * 0.22);
  ctx.fill();
  // The hairline the UI draws in the icon's own hue (12 %).
  ctx.strokeStyle = fg;
  ctx.globalAlpha = 0.12;
  ctx.lineWidth = SIZE / 64;
  ctx.beginPath();
  ctx.roundRect(ctx.lineWidth / 2, ctx.lineWidth / 2, SIZE - ctx.lineWidth, SIZE - ctx.lineWidth, SIZE * 0.22);
  ctx.stroke();
  ctx.globalAlpha = 1;

  ctx.fillStyle = fg;
  ctx.font = font;
  ctx.textAlign = "center";
  ctx.textBaseline = "alphabetic";
  // Centre the letter's ink, not its line box.
  const m = ctx.measureText(letter);
  const y = SIZE / 2 + (m.actualBoundingBoxAscent - m.actualBoundingBoxDescent) / 2;
  ctx.fillText(letter, SIZE / 2, y);

  return canvas.toDataURL("image/png").split(",")[1];
}
