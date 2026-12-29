# Writing the handbook

The rules for the pages of the handbook on [paxon.app](https://paxon.app/hb/en/index). What is
marked ✓ is checked by a test, the rest is up to who writes.

## Files

| File | Content |
|---|---|
| `<lang>/<id>.md` | a page; `<id>` is the same in every language and never changes: the program and the READMEs link to it |
| `toc.json` | order, parts, and per language title, address (`slug`) and description of each page |
| `drawings/<id>.svg` | a drawing, its texts as `{{key}}` |
| `drawings/labels.json` | the texts of the drawings per language |
| `translated.txt` | the German page each translation was made from, as a hash; written by the test |

- A change to the surface or the behaviour of the program changes the page too, in German and
  English, in the same commit.
- A published `slug` stays, even if the title changes: others link to it.
- What only a later version can do stands in a box `::: since X.Y.Z`. The website shows "from
  version ..." until that version is out, then only the content.

## Readers

- They are licensed radio amateurs, expert users: concise technical language with the usual terms
  (frame, `SABM`, N(R), DCD, deviation, PTT). No explanation of what the licence exam covers, no
  chatty sentences, no beginner's tone. This goes for translations and drawings as well.
- Many use Paxon only as a terminal. The parts for them never name the core, the service, the
  relay or PaxNet ✓; the parts marked `optional` in `toc.json` do, and so does `reference`.
- The task comes before the function: numbered steps, one action each. Settings and commands are
  tables, faults are definition lists: what one sees, then cause and remedy.
- Experiments (Settings › Advanced › Experiments) are not described, only the button and the dialog
  in general, in `reference#experiments` ✓: no page, no section, no kind of device of an experiment.
  It gets its pages when it is none any more.
- 6PACK goes before KISS: it is what we recommend for a TNC that can do both, KISS for those without
  6PACK. Both are named in this order.
- Only what has been looked up in the source or in the running program. A page says so if the
  devices or templates it describes have not been tried with real hardware.

## Text

- **Bold is for names of the program only**, written exactly as in the program's language ✓, menu paths
  with `›`: `**Extras › Einstellungen › Geräte**` ✓. Emphasis is *italic*.
- Keys, commands, callsigns, addresses, values to enter and kinds of devices stand in backticks.
- Quotation marks are guillemets ✓: `»…«` in German and English, `«…»` in the others.
- The systems are named in the order Linux, macOS, Windows.
- A connection's *Kanal* (channel) is not a *Funkkanal* (radio channel, port): do not mix them.
- Examples use made-up stations (`DL1ABC`, `DB0XYZ`, `DB0ABC`), addresses of 192.0.2.0/24 and
  `example.org`, invented keys and passwords.
- No text or code from the documentation of other nodes (FlexNet, (X)NET, conversd), only facts.

### Languages

German and English are written together, the others are translated from the German page. Names and
terms are those of `crates/i18n/texts/<lang>.toml`, one term per German term.

| | Address | Typography and words |
|---|---|---|
| de | du | |
| en | you | British spelling (behaviour, neighbour), but dialog |
| fr | vous | `’`; a non-breaking space inside `« »` and before `: ; ? !` ✓ |
| es | tú | |
| it | tu | `’` |
| pt | formal (Escolha) | European Portuguese. *node*, *beacon* (masculine), *desvio* for the deviation, never nó, baliza, excursão ✓. *desvio* is the frequency shift too: do not list the two side by side |
| nl | je | `’` |

"Core" stays *core* in every language.

## Markdown

Without HTML. The website (Paxon-Web, `Handbook.cs`) and the PDF (`Handbook.Print.cs`) set the
same files; a new kind of block needs a case in both.

- The title is in `toc.json`; headings start at `##` ✓, and each has an `{#id}` ✓, the same in every
  language ✓.
- Links: `[text](page:<id>#<anchor>)` ✓, else `https://` ✓.
- Pictures: `![caption](scene:<id>)`, with `#marks` for numbered areas, and
  `![caption](drawing:<id>)`, each in a paragraph of its own, always with a caption ✓.
- Boxes ✓: `::: tip`, `::: warning`, `::: more` (leads to a part marked `optional`), `::: since X.Y.Z`,
  closed by `:::`.
- LF line endings ✓.

### Pictures

Windows are never photographed: the program draws them, in every language, from the scenes in
`crates/paxon/src/app/scenes.rs`. A new picture needs an entry in `ALL` there. Every scene and every
drawing is used on a page ✓. The pictures are not committed; CI draws them. A drawing is 360 units
wide, in the colours of those there, and readable on a phone; look at it in every language, texts
differ in length.

### Pages with a fixed content

- Every kind of device but those of an experiment has a page of its own ✓, linked from `choose-device` ✓, with the headings Suitable
  devices `{#hardware}`, Requirements `{#needs}`, Setting up `{#setup}`, Settings `{#settings}` and
  Troubleshooting `{#trouble}`; all but Settings are required ✓.
- `remote-commands` has all remote commands with their default ✓, `paxnet-visitor` and
  `paxnet-sysop` all commands of the prompt ✓, `convers` those of the convers ✓, `reference` all
  options of `paxon` and `paxon-core` ✓.
- A new form of the program needs its page in `crates/paxon/src/handbook.rs` (F1) ✓.

## Checking

```
cargo test -p paxon --release --features scenes --test handbook -- --nocapture
cargo test -p i18n --test conventions
cargo run -p paxon-dev --release -- --handbook out/handbook
```

The first lists the translations whose German page has changed since; of those it asks only for names,
links and typography. `PAXON_HANDBOOK_LANG=fr` checks one language alone. After translating,
`PAXON_TRANSLATED=fr/kiss,nl` (pages or whole languages) with the same test records it in
`translated.txt`: set it only for pages that really have been brought up to date.
