# Images: redraw brief

The program's images besides the command bar (`resources/toolbar`) were bitmaps and JPEG
pictures of Paxon 3. All but the logo were redrawn as SVG in the style of the command bar's
images (see `resources/toolbar/PROMPT.md`: grid, look, palette and the allowed SVG elements
apply here too).

## Prompt

> Redraw every bitmap and picture of `resources/images` as SVG. Keep what each shows, so that a
> user of Paxon finds it again at a glance, but draw it as a modern Windows 11 colour image
> (Fluent style), sharp at 100 %, 150 % and 200 %, with the rules and the palette of the
> command bar's images. An image list becomes a folder of `NN-name.svg` (NN: the index the
> program uses), a picture one file, a button glyph `glyph-<name>.svg`.
>
> | File | Size | Was | Draw |
> |---|---|---|---|
> | `ChannelState/00-free.svg` | 10×13 | grey outline of a page | the outline of a page with a folded corner, grey, empty |
> | `ChannelState/01-connected.svg` | 10×13 | white page | the page white with a dark grey outline |
> | `ChannelState/02-received.svg` | 10×13 | yellow page | the page yellow with text lines: something came |
> | `Console/01-erase.svg` | 8×9 | small red X | red X (as the command bar's 19) |
> | `Console/03-read.svg` | 8×9 | small green check | green check (as 18) |
> | `Console/04-list.svg` | 8×9 | grey ball | grey ball: a line of a mailbox list |
> | `Console/05-connected.svg` | 8×9 | dark square | green lamp: the status line of a connection made |
> | `Console/06-disconnected.svg` | 8×9 | dark square, light stroke | red lamp with a white bar: a connection ended |
> | `StationDatabase/00-station.svg` | 12×13 | grey person | a blue person (head and shoulders), as in the command bar's Stations |
> | `DeviceReady.svg` | 13×13 | two outlined boxes | a grey radio device with an antenna and a green lamp |
> | `DeviceNotReady.svg` | 13×13 | a device with a red exclamation mark | the device with a red lamp and a red badge with a white "!" |
> | `glyph-up.svg`, `glyph-down.svg` | 16×16 | grey arrows | grey arrows up and down |
> | `glyph-play.svg` | 8×9 | two triangles (normal, disabled) | one dark triangle; a disabled button greys it |
> | `glyph-templates.svg` | 7×4 | small black triangle | the triangle of a drop-down |
> | `Logo.svg` (draft) | 320×148 | "paxon" in burning letters (JPEG) | "paxon" in heavy rounded letters with a fire gradient (yellow, orange, red, blue at the foot), outlined dark blue, flames rising behind them; transparent |
> | `Connect.svg` | 48×200 | sky with clouds, "Connect" upright (JPEG) | blue sky gradient with soft clouds, "Connect" in white reading upward |
> | `SendFileWizard.svg` | 482×48 | sky, "Paxon", folder with arrow (JPEG) | blue sky with clouds, "Paxon" in white on the left, the command bar's Send image at the right |

The logo of the splash screen and the Info dialog stays the pixel picture `Logo.jpg` for now;
the SVG drawn for it is kept as a draft in `resources/drafts/Logo.svg` (not built in).

The letters of the pictures are paths: the outlines of Selawik Bold (`resources/fonts`, SIL
OFL), so no font is needed to draw them. Flames and clouds are paths and ellipses with
gradients, no filters.

## Rendering

The images were checked with resvg at 100, 150 and 200 % on a light and a dark background,
beside the old bitmaps. The program embeds every SVG of this folder and its subfolders
(`crates/paxon/build.rs`); the image lists, pictures and button glyphs are rendered for the
physical pixels they cover (`widgets::vector`, `widgets::images::Picture`). The console's
gutter images are embedded by the widgets themselves (`widgets::console`).
