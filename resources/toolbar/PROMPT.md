# Toolbar icons: redraw brief

The prompt used to redraw the 16×16 pixel icons of `resources/images/Toolbar-small-high.bmp`
(24 cells, magenta `#FF00FF` as transparency) as vector images. The SVGs in this folder are the
result; the bitmap has since been removed (it is in the history before the switch to SVG).

## Prompt

> Redraw each cell of Paxon's toolbar strip as one SVG, `NN-name.svg`, NN being its index in the
> image list (the index the forms use). Keep what each icon shows, so that a user of Paxon finds
> it again at a glance, but draw it as a modern Windows 11 colour icon (Fluent style), not as a
> scaled-up pixel image.
>
> **Grid.** `viewBox="0 0 16 16"`, `width="16" height="16"`. The icon is designed for 16 px and
> must stay sharp at 16 px (100 %), 24 px and 32 px (150 %, 200 %). Straight edges lie on whole
> pixels; 1 px strokes are centred on half pixels (`x="2.5"`). Keep about 0.5 px free at the
> edges; nothing outside the 16×16 box. No text, no `<image>`, no filters, no CSS, no external
> references: only `path`, `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `g`,
> `linearGradient`/`radialGradient`, `clipPath` and `use`, so that any renderer (resvg, a
> browser, Windows) draws it the same.
>
> **Look.** Flat shapes with a soft top-to-bottom gradient (light top, one step darker bottom)
> and a 1 px outline in a darker shade of the same hue (never pure black), so the icon stands on
> the light toolbar of Windows 11 and also on a dark one. Rounded corners of 0.5–1.5 px. Few
> details: at 16 px only what reads as a shape survives. A status modifier (cross, check) is a
> badge, a circle with a white 1 px ring, in the corner where it hides least of the icon,
> unless the cross *is* the icon.
>
> **Palette.** Blue `#3B8EEA`→`#1F6FC9`, outline `#17528F`; green `#4CB860`→`#2E9444`, outline
> `#1F6E30`; red `#F0484B`→`#C92A2D`, outline `#8E1A1C`; folder yellow `#FFD66B`→`#F2B53A`,
> outline `#B8862B`; paper `#FFFFFF`→`#EEF2F6`, outline `#7D8A99`, text lines `#9DB4CC`;
> device grey `#F1F3F5`→`#C9CED5`, outline `#5C6672`; screen `#2C6BC4`→`#163F80`; neutral grey
> (disabled) `#C4C8CD`→`#9AA0A8`, outline `#6B7178`.
>
> **Cells.** What each pixel icon shows and what to draw:
>
> | # | Action | Pixel icon shows | Draw |
> |---|---|---|---|
> | 0 | Connect | globe (green land, blue sea) behind a computer with monitor | blue globe with green continents top left, a grey monitor with blue screen bottom right in front |
> | 1 | Disconnect | the same, crossed out with a big red X | icon 0 with a red cross badge bottom left (on the globe, the monitor stays visible) |
> | 2 | Send (file) | open yellow folder with papers, red arrow out to the right | yellow folder with a sheet, red arrow leaving to the right |
> | 3 | Save (to file) | the folder, red arrow on the left | yellow folder with a sheet, red arrow coming in from the left |
> | 4 | (unused) | two windows: red title bar in front, blue window with text lines behind | two overlapping windows, back one blue with text lines, front one with red title bar |
> | 5 | Settings | a tool lying diagonally (grey metal, cyan handle) | a turquoise gear (eight teeth, a round hole in the middle), the usual symbol of settings today; the turquoise keeps the colour of the old tool's handle |
> | 6 | Language | a big blue letter A with a grey quill at its foot | a blue letter A (drawn as shapes, not text) with a small grey quill bottom right |
> | 7, 8 | (empty) | – | none |
> | 9 | Stop | red ball with a white X | red circle with a white cross |
> | 10 | Stop (nothing to stop) | the same in grey | grey circle with a white cross |
> | 11 | Stations | two persons side by side, nearly the same size, heads at the top, bodies at the bottom; grey right in front, blue left half behind it | the same arrangement: two persons (head and shoulders) of the same size side by side, blue left behind, grey right in front, heads in the upper half, shoulders filling the lower half |
> | 12 | Edit templates | a page with text and a yellow pencil | a sheet with lines, a yellow pencil diagonally across its lower right |
> | 13 | Cut | open scissors, blue handles at the bottom | scissors with open grey blades up, blue ring handles down |
> | 14 | Copy | two pages, one over the other | two sheets with lines, offset diagonally |
> | 15 | Paste | clipboard with a page on it | yellow-brown clipboard with metal clip, a sheet in front at the lower right |
> | 16 | Delete | big red X | red X of two rounded strokes |
> | 17 | Unmark message | small grey dot | small grey dot (circle, about 6 px) |
> | 18 | Mark to be read | small green check | green check mark |
> | 19 | Mark to be erased | small red X | small red X |
> | 20 | Send commands | a diagonal olive/brown stroke with a guard (a wand or bolt) | a wooden magic wand lying diagonally, white tip, a yellow sparkle above it |
>
> 17–19 stay small (about 8×8 px in the middle), as in the original: they mark list entries.

## Rendering

The SVGs were checked with resvg (the renderer a Rust program would use, on top of the
tiny-skia the widgets already draw with) at 16, 24 and 32 px, on a light and a dark background,
beside the old icon; `out/toolbar/compare.png` is that sheet (not committed).

The program embeds these files (`crates/paxon/build.rs`, by the index their name begins with)
and loads the image list `TOOLBAR_IMAGES` from them (`crates/paxon/src/app/images.rs`); the
widgets render each image for the physical pixels it covers (`widgets::vector`: 16 px at
100 %, 24 at 150 %, 32 at 200 %). The bitmap is gone; the other images of the program
followed (`resources/images/PROMPT.md`).
