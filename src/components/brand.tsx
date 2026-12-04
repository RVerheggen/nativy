// The Fold lockup and symbol, drawn for the screen they are on.
//
// An SVG <img> scaled to 28 px puts the wordmark's 5.2-unit strokes at
// 2.35 px (2.94 px at 125 %), with every edge between two pixels, so it
// looks soft next to hinted text. This component rebuilds the same geometry
// in device pixels: stroke widths are whole pixels, the straight edges of
// stems, x-height, baseline and the symbol's verticals sit on the pixel
// grid, and the element itself is nudged onto a whole device pixel.
// Curves and diagonals are left to anti-aliasing, as in any typeface.

import { useEffect, useLayoutEffect, useMemo, useRef, useState, type RefObject } from "react";

function useDevicePixelRatio(): number {
  const [dpr, setDpr] = useState(() => window.devicePixelRatio || 1);
  useEffect(() => {
    const mq = window.matchMedia(`(resolution: ${dpr}dppx)`);
    const onChange = () => setDpr(window.devicePixelRatio || 1);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, [dpr]);
  return dpr;
}

interface Geometry {
  width: number;
  height: number;
  symbol: { deep: string; main: string };
  word?: { rects: [number, number, number, number][]; strokes: string; stroke: number; fills: string; dot: [number, number, number] };
}

const r = Math.round;

/** Symbol paths with x snapped; `X`/`Y` map brand units to device pixels. */
function symbolPaths(X: (v: number) => number, Y: (v: number) => number) {
  return {
    deep: `M${X(6)} ${Y(27)}L${X(24)} ${Y(41)}L${X(24)} ${Y(47)}L${X(6)} ${Y(58)}Z M${X(58)} ${Y(37)}L${X(40)} ${Y(23)}L${X(40)} ${Y(17)}L${X(58)} ${Y(6)}Z`,
    main: `M${X(6)} ${Y(6)}L${X(58)} ${Y(37)}L${X(58)} ${Y(58)}L${X(6)} ${Y(27)}Z`,
  };
}

function lockupGeometry(heightCss: number, dpr: number): Geometry {
  // Brand lockup viewBox: x 4..211, y 2..64; wordmark group at (72, 5).
  const u = (heightCss * dpr) / 62;
  const X = (v: number) => r((v - 4) * u);
  const Y = (v: number) => r((v - 2) * u);
  const wx = (v: number) => X(v + 72);
  const wy = (v: number) => Y(v + 5);
  const fx = (v: number) => (v + 72 - 4) * u; // unsnapped, for diagonals
  const fy = (v: number) => (v + 5 - 2) * u;
  const S = Math.max(1, r(5.2 * u));
  const T = wy(14);
  const B = wy(40);

  // n: two stems and an arch whose outer top meets the x-height.
  const nL = wx(0);
  const nR = wx(17.4);
  const nR2 = (nR - nL) / 2;
  const nCy = T + S / 2 + nR2;
  // a: a circle as tall as the x-height, sharing its right edge with the stem.
  const aRight = wx(54.6);
  const aStem = aRight - S;
  const D = B - T;
  // t, i
  const tStem = wx(60.7);
  const iStem = wx(75);

  const rects: [number, number, number, number][] = [
    [nL, T, S, B - T],
    [nR, nCy, S, B - nCy],
    [aStem, T, S, B - T],
    [tStem, wy(7), S, B - wy(7)],
    [wx(57.4), T, wx(69.2) - wx(57.4), S],
    [iStem, T, S, B - T],
  ];
  const strokes =
    `M${nL + S / 2} ${nCy}A${nR2} ${nR2} 0 0 1 ${nR + S / 2} ${nCy}` +
    `M${aRight - S / 2} ${T + D / 2}A${(D - S) / 2} ${(D - S) / 2} 0 1 0 ${aRight - D + S / 2} ${T + D / 2}` +
    `A${(D - S) / 2} ${(D - S) / 2} 0 1 0 ${aRight - S / 2} ${T + D / 2}`;
  const desc = wy(56);
  const fills =
    `M${wx(84)} ${T}L${wx(89.6)} ${T}L${fx(96)} ${fy(32.5)}L${wx(102.4)} ${T}L${wx(108)} ${T}L${wx(99)} ${B}L${wx(93)} ${B}Z` +
    `M${wx(111)} ${T}L${wx(116.6)} ${T}L${fx(123)} ${fy(32.5)}L${wx(129.4)} ${T}L${wx(135)} ${T}L${wx(120.5)} ${desc}L${wx(114.9)} ${desc}L${fx(120.2)} ${fy(40.6)}Z`;

  return {
    width: X(211),
    height: Y(64),
    symbol: symbolPaths(X, Y),
    word: { rects, strokes, stroke: S, fills, dot: [iStem + S / 2, fy(7.6), 3.1 * u] },
  };
}

function symbolGeometry(sizeCss: number, dpr: number): Geometry {
  const u = (sizeCss * dpr) / 52;
  const X = (v: number) => r((v - 6) * u);
  return { width: X(58), height: X(58), symbol: symbolPaths(X, X) };
}

/** Nudge an element so its top-left corner lands on a whole device pixel. */
function usePixelSnap(ref: RefObject<SVGSVGElement | null>, dpr: number, deps: unknown) {
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const snap = () => {
      el.style.transform = "";
      const box = el.getBoundingClientRect();
      const dx = (r(box.left * dpr) - box.left * dpr) / dpr;
      const dy = (r(box.top * dpr) - box.top * dpr) / dpr;
      el.style.transform = Math.abs(dx) > 0.01 || Math.abs(dy) > 0.01 ? `translate(${dx}px, ${dy}px)` : "";
    };
    snap();
    const ro = new ResizeObserver(snap);
    ro.observe(document.documentElement);
    return () => ro.disconnect();
  }, [ref, dpr, deps]);
}

export function BrandLockup({ height, className }: { height: number; className?: string }) {
  const dpr = useDevicePixelRatio();
  const g = useMemo(() => lockupGeometry(height, dpr), [height, dpr]);
  const ref = useRef<SVGSVGElement>(null);
  usePixelSnap(ref, dpr, g);
  const w = g.word!;
  return (
    <svg
      ref={ref}
      className={`brand-lockup${className ? ` ${className}` : ""}`}
      width={g.width / dpr}
      height={g.height / dpr}
      viewBox={`0 0 ${g.width} ${g.height}`}
      role="img"
      aria-label="Nativy"
      shapeRendering="geometricPrecision"
    >
      <path d={g.symbol.deep} fill="#EA580C" />
      <path d={g.symbol.main} fill="#F97316" />
      <g className="brand-lockup__word">
        {w.rects.map(([x, y, rw, rh], i) => (
          <rect key={i} x={x} y={y} width={rw} height={rh} />
        ))}
        <path d={w.strokes} fill="none" stroke="currentColor" strokeWidth={w.stroke} />
        <path d={w.fills} />
        <circle cx={w.dot[0]} cy={w.dot[1]} r={w.dot[2]} />
      </g>
    </svg>
  );
}

export function BrandSymbol({ size, label = "Nativy" }: { size: number; label?: string }) {
  const dpr = useDevicePixelRatio();
  const g = useMemo(() => symbolGeometry(size, dpr), [size, dpr]);
  const ref = useRef<SVGSVGElement>(null);
  usePixelSnap(ref, dpr, g);
  return (
    <svg ref={ref} className="brand-symbol" width={g.width / dpr} height={g.height / dpr} viewBox={`0 0 ${g.width} ${g.height}`} role="img" aria-label={label}>
      <path d={g.symbol.deep} fill="#EA580C" />
      <path d={g.symbol.main} fill="#F97316" />
    </svg>
  );
}
