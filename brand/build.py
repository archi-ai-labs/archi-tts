"""Build the Archi AI Labs "Nhuộm chàm" pixel brand assets (SVG) into this folder.

The marks are drawn as shapes (0..1 across the grid) and rasterised onto an N×N pixel grid inside a
64-unit viewBox, inset 5. N = 24 (chosen 2026-12-02), so one pixel is 2.25 units. The wordmark uses the
same pixel size, with two-pixel strokes so it is as heavy as the A in the mark.
Run: python3 brand/build.py
"""

from __future__ import annotations

from collections.abc import Callable
from pathlib import Path

HERE = Path(__file__).parent

INDIGO = "#1d2b64"       # chàm: plate, page background
INDIGO_DEEP = "#121a40"  # chàm đậm: diamond field, panels
UNDYED = "#f4f6fb"       # vải mộc: the undyed A, text on indigo
TURMERIC = "#e0a73a"     # nghệ: tips, product glyphs, primary action
INDIGO_PALE = "#8fa3e0"  # chàm nhạt: dye line, stitches, secondary text on indigo
INDIGO_INK = "#3a4a8c"   # secondary text on light backgrounds (contrast ≥ 4.5:1 on vải mộc)

N = 24
INSET = 5
CELL = (64 - 2 * INSET) / N  # 2.25

Cells = dict[str, list[tuple[int, int]]]
Shape = Callable[[float, float], bool]


# --- marks --------------------------------------------------------------------------------------

def _rect(x0: float, x1: float, y0: float, y1: float) -> Shape:
    return lambda u, v: x0 <= u <= x1 and y0 <= v <= y1


def _letter_a(u: float, v: float) -> bool:
    legs = _rect(.333, .444, .29, .778)(u, v) or _rect(.556, .667, .29, .778)(u, v)
    bar = _rect(.333, .667, .47, .556)(u, v)
    k = v - .167  # roof: a chevron from the apex down to the legs
    roof = 0 <= k <= .163 and (k - .06) <= abs(u - .5) <= (.06 + k)
    return legs or bar or roof


GLYPH: dict[str, Shape] = {
    "main": _letter_a,
    "tts": lambda u, v: (_rect(.222, .333, .389, .611)(u, v) or _rect(.444, .556, .222, .778)(u, v)
                         or _rect(.667, .778, .333, .667)(u, v)),
}


def mark_cells(kind: str, n: int = N) -> Cells:
    assert n % 2 == 0, "even grid keeps the diamond symmetric"
    c, half = (n - 1) / 2, n / 2
    t = max(1, round(n / 18))  # dye-line thickness grows with the grid so it never turns to a hairline
    out: Cells = {}
    for y in range(n):
        for x in range(n):
            d = abs(x - c) + abs(y - c)
            fill = None
            if half - t < d <= half:
                tip = abs(x - c) <= t - .5 or abs(y - c) <= t - .5
                fill = TURMERIC if tip else INDIGO_PALE
            elif d <= half - t and kind == "main":
                fill = INDIGO_DEEP
                near_glyph = any(GLYPH[kind]((x + i + .5) / n, (y + j + .5) / n) for i in (-1, 0, 1) for j in (-1, 0, 1))
                if d == half - t - 1 and (x + y) % 2 == 0 and not near_glyph:
                    fill = INDIGO_PALE  # stitch row, kept one pixel clear of the letter
            if GLYPH[kind]((x + .5) / n, (y + .5) / n) and d <= half - t:
                fill = UNDYED if kind == "main" else TURMERIC
            if fill:
                out.setdefault(fill, []).append((x, y))
    return out


def _paths(cells: Cells, ox: float, oy: float, cell: float) -> str:
    # One path per colour so cells sharing an edge rasterise together (no hairline seams when scaled).
    # Consecutive cells in a row merge into one rectangle to keep the files small.
    f = lambda v: f"{v:.2f}".rstrip("0").rstrip(".")
    parts = []
    for fill, pts in cells.items():
        runs, d = sorted(set(pts), key=lambda p: (p[1], p[0])), []
        i = 0
        while i < len(runs):
            x, y = runs[i]
            j = i
            while j + 1 < len(runs) and runs[j + 1] == (runs[j][0] + 1, y):
                j += 1
            w = (j - i + 1) * cell
            d.append(f"M{f(ox + x * cell)} {f(oy + y * cell)}h{f(w)}v{f(cell)}h-{f(w)}z")
            i = j + 1
        parts.append(f'<path fill="{fill}" d="{"".join(d)}"/>')
    return "".join(parts)


def mark(kind: str, plate: bool) -> str:
    bg = f'<rect x="1" y="1" width="62" height="62" rx="5" fill="{INDIGO}"/>' if plate else ""
    return bg + _paths(mark_cells(kind), INSET, INSET, CELL)


# --- wordmark -----------------------------------------------------------------------------------

# 7-row pixel lowercase (x-height rows 2..6), drawn at double resolution: every pixel becomes 2×2,
# and diagonal joins get a half-step so curves read smooth at the finer grid.
FONT = {
    "a": ["....", "....", ".###.", "....#", ".####", "#...#", ".####"],
    "r": ["....", "....", "#.##", "##..", "#...", "#...", "#..."],
    "c": ["....", "....", ".###", "#...", "#...", "#...", ".###"],
    "h": ["#...", "#...", "###.", "#..#", "#..#", "#..#", "#..#"],
    "i": ["#", ".", "#", "#", "#", "#", "#"],
    "l": ["#", "#", "#", "#", "#", "#", "#"],
    "b": ["#...", "#...", "###.", "#..#", "#..#", "#..#", "###."],
    "s": ["....", "....", ".###", "#...", ".##.", "...#", "###."],
    "t": [".#..", ".#..", "###.", ".#..", ".#..", ".#..", "..##"],
    "-": ["...", "...", "...", "...", "###", "...", "..."],
}


def _fine(glyph: list[str]) -> set[tuple[int, int]]:
    lit = {(x, y) for y, r in enumerate(glyph) for x, ch in enumerate(r) if ch == "#"}
    out = {(2 * x + i, 2 * y + j) for x, y in lit for i in (0, 1) for j in (0, 1)}
    for x, y in lit:
        for dx in (-1, 1):
            for dy in (-1, 1):
                if (x + dx, y + dy) in lit and (x + dx, y) not in lit and (x, y + dy) not in lit:
                    corner = (2 * x + (dx > 0), 2 * y + (dy > 0))
                    out.add((corner[0] + dx, corner[1]))
    return out


def _word(text: str, colours: list[str], ox: float, oy: float, cell: float) -> tuple[str, float]:
    """Pixel wordmark on the fine grid. `colours` per space-separated word. Returns (svg, width)."""
    cells: Cells = {}
    col, word = 0, 0
    for ch in text:
        if ch == " ":
            col += 5
            word += 1
            continue
        g = FONT[ch]
        for x, y in _fine(g):
            cells.setdefault(colours[min(word, len(colours) - 1)], []).append((col + x, y))
        col += 2 * max(len(r) for r in g) + 2
    return _paths(cells, ox, oy, cell), (col - 2) * cell


# --- files --------------------------------------------------------------------------------------

def svg(view_w: float, view_h: float, body: str, label: str) -> str:
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {view_w:g} {view_h:g}" fill="none" '
            f'role="img" aria-label="{label}">{body}</svg>\n')


def lockup(text: str, colours: list[str], label: str, kind: str = "main", plate: bool = False) -> str:
    height = 14 * CELL
    word, w = _word(text, colours, 64 + 12, 32 - height / 2, CELL)
    return svg(round(64 + 12 + w + 4, 2), 64, mark(kind, plate) + word, label)


def main() -> None:
    files = {
        "archi-labs-mark.svg": svg(64, 64, mark("main", False), "Archi AI Labs"),
        "archi-labs-logo-dark.svg": lockup("archi labs", [UNDYED, INDIGO_PALE], "Archi AI Labs"),
        "archi-labs-logo-light.svg": lockup("archi labs", [INDIGO, INDIGO_INK], "Archi AI Labs"),
        "archi-tts-icon.svg": svg(64, 64, mark("tts", True), "archi-tts"),
        "archi-tts-logo-dark.svg": lockup("archi-tts", [UNDYED], "archi-tts", "tts", True),
        "archi-tts-logo-light.svg": lockup("archi-tts", [INDIGO], "archi-tts", "tts", True),
        "favicon.svg": svg(64, 64, mark("tts", True), "archi-tts"),
    }
    for name, body in files.items():
        (HERE / name).write_text(body, encoding="utf-8")
        print(name, len(body), "bytes")
    inject_web({"brand-icon": files["archi-tts-icon.svg"], "lab-mark": files["archi-labs-mark.svg"]})


WEB_PAGE = HERE.parent / "src" / "archi_tts" / "web_static" / "index.html"


def inject_web(blocks: dict[str, str]) -> None:
    """Write the icon into the web page's <template id="..."> slot so the page needs no extra files."""
    import re

    html = WEB_PAGE.read_text(encoding="utf-8")
    for slot, body in blocks.items():
        html, n = re.subn(rf'(<template id="{slot}">).*?(</template>)', lambda m: m[1] + body.strip() + m[2], html,
                          count=1, flags=re.S)
        assert n == 1, f"slot {slot} not found in {WEB_PAGE}"
    WEB_PAGE.write_text(html, encoding="utf-8")
    print(WEB_PAGE.name, "brand slots updated")


if __name__ == "__main__":
    main()
