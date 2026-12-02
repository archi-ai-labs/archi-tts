# Brand: Nhuộm chàm

Archi AI Labs identity, chosen 2026-12-02: indigo-dyed cloth and the stepped "mắt trám" diamond, drawn in
pixels. The mark is a diamond on a 24×24 pixel grid with an undyed A in the middle; each product keeps the
diamond and swaps the A for its own glyph in turmeric. The wordmark uses the same pixel size (2.25 units
in the 64-unit box) with two-pixel strokes.

| File | Use |
|---|---|
| `archi-labs-mark.svg` | Lab mark alone |
| `archi-labs-logo-dark.svg` / `-light.svg` | Mark + pixel wordmark "archi labs", for dark / light backgrounds |
| `archi-tts-icon.svg` | archi-tts product icon (sound bars) on an indigo plate |
| `archi-tts-logo-dark.svg` / `-light.svg` | Product lockup |
| `favicon.svg` | Browser tab icon for the voice-test page |
| `tokens.css` | Brand colours and font |

Regenerate after changing a shape, colour or `N`: `python3 brand/build.py`. Marks are drawn as shapes and
rasterised to the grid, so `N` alone sets the resolution. Output is paths only, no `<text>`, one path per
colour so scaled marks show no seams between cells.

Rules: lowercase name, no rotation, no shadow, clear space around the mark of half its height.
Turmeric is the only accent; red stays for errors.
