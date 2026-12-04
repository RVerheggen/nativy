"""Build src-tauri/icons/icon.ico from the Fold symbol, one hand-snapped
drawing per size.

Why not `tauri icon`: it renders the macOS artwork (tile at 80% of the
canvas) and only includes 16, 24, 32, 48, 64 and 256 px. Windows shows icons
edge to edge and asks for 20, 30, 36, 40… at 125–250 % display scaling, so
the title bar and taskbar ended up small and resampled. Here every size gets
its own SVG with the tile and the symbol's vertical edges on whole pixels.
The SVGs are rasterised with the Tauri CLI (resvg) and packed as PNG frames.

Usage: python scripts/windows-icon.py
"""

import os
import shutil
import struct
import subprocess
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "src-tauri", "icons", "icon.ico")
SIZES = [16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 128, 256]

TILE = "#171717"
EDGE = "#303030"
EMBER = "#F97316"
EMBER_DEEP = "#EA580C"


def svg_for(n: int) -> str:
    # Small sizes fill the whole square; larger ones keep a hairline margin.
    m = 0 if n <= 24 else max(1, round(n / 40))
    t = n - 2 * m
    r = round(t * 0.2245)  # brand tile: rx 185 on 824
    # Symbol: 520/824 of the tile, centred on whole pixels.
    s = round(t * 0.631)
    if (t - s) % 2:
        s += 1
    ox = oy = m + (t - s) // 2

    def x(v: float) -> int:  # symbol units 0..52 -> px, snapped
        return ox + round(s * v / 52)

    def y(v: float) -> float:
        return oy + round(s * v / 52 * 2) / 2

    deep = (
        f"M{x(0)} {y(21)} L{x(18)} {y(35)} L{x(18)} {y(41)} L{x(0)} {y(52)}Z "
        f"M{x(52)} {y(31)} L{x(34)} {y(17)} L{x(34)} {y(11)} L{x(52)} {y(0)}Z"
    )
    main = f"M{x(0)} {y(0)} L{x(52)} {y(31)} L{x(52)} {y(52)} L{x(0)} {y(21)}Z"
    edge = ""
    if n >= 32:
        edge = (
            f'<rect x="{m + 0.5}" y="{m + 0.5}" width="{t - 1}" height="{t - 1}" '
            f'rx="{r - 0.5}" fill="none" stroke="{EDGE}" stroke-width="1"/>'
        )
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{n}" height="{n}" viewBox="0 0 {n} {n}">'
        f'<rect x="{m}" y="{m}" width="{t}" height="{t}" rx="{r}" fill="{TILE}"/>{edge}'
        f'<path d="{deep}" fill="{EMBER_DEEP}"/><path d="{main}" fill="{EMBER}"/></svg>'
    )


def render(n: int, work: str) -> bytes:
    src = os.path.join(work, f"s{n}.svg")
    with open(src, "w", encoding="utf-8") as f:
        f.write(svg_for(n))
    out = os.path.join(work, f"o{n}")
    npx = shutil.which("npx") or "npx"
    subprocess.run(
        [npx, "tauri", "icon", src, "-o", out, "--png", str(n)],
        cwd=ROOT,
        check=True,
        capture_output=True,
    )
    with open(os.path.join(out, f"{n}x{n}.png"), "rb") as f:
        return f.read()


def write_ico(frames: list[tuple[int, bytes]], path: str) -> None:
    header = struct.pack("<HHH", 0, 1, len(frames))
    offset = 6 + 16 * len(frames)
    entries, data = b"", b""
    for n, png in frames:
        dim = 0 if n >= 256 else n
        entries += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(png), offset + len(data))
        data += png
    with open(path, "wb") as f:
        f.write(header + entries + data)


def main() -> None:
    with tempfile.TemporaryDirectory() as work:
        frames = [(n, render(n, work)) for n in SIZES]
    write_ico(frames, OUT)
    print(f"wrote {OUT} ({', '.join(str(n) for n, _ in frames)} px)")


if __name__ == "__main__":
    main()
