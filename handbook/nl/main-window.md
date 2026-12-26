Het hoofdvenster tijdens een verbinding met `DB0XYZ`:

![Het hoofdvenster tijdens een verbinding met DB0XYZ](scene:main-connected#marks)

1. *Menubalk*
2. *Computer en apparaten*: de computer waarop Paxon werkt, ernaast het antennesymbool met de status van de apparaten
3. *Werkbalk*
4. *Uitvoervenster* van het gekozen kanaal
5. *Invoervak*
6. *Kanaalbalk*
7. *Monitor*: verzonden en ontvangen frames van alle radiokanalen
8. *Statusbalk*: status van de gekozen verbinding

De verdeling tussen uitvoervenster, invoervak en monitor is met de muis te wijzigen.

## Uitvoervenster {#console}

Elk kanaal heeft een eigen uitvoervenster.

| Kleur | Betekenis |
|---|---|
| Blauw | ontvangen tekst |
| Rood | verzonden tekst |
| Zwart | statusmeldingen zoals «Verbonden met DB0XYZ» |

Een groene stip aan de rand markeert het begin van een verbinding. De lettergrootte wijzig je met `Ctrl` en `+` of `-`, `Ctrl` en `0`
zet hem terug.

## Invoervak {#input}

`Enter` verzendt de regel waarin de cursor staat. Verzonden regels blijven staan en kun je met `Enter` opnieuw verzenden. `Ctrl` en
`Enter` voegt een regel in zonder te verzenden.

## Kanaalbalk {#channels}

Elk kanaal heeft plaats voor één verbinding. Je wisselt met de muis of met `F1` tot `F10`. Het pictogram toont de status:

- grijs blad: vrij,
- wit blad: verbonden, geen ongelezen tekst,
- geel blad: ongelezen tekst.

Het aantal kanalen staat onder **Extra › Instellingen › Algemeen**.

## Monitor {#monitor}

De monitor toont verzonden frames rood, ontvangen blauw en hun inhoud groen:

```
[000: DB0XYZ > DL1ABC I23+]
```

Hier zendt `DB0XYZ` op het eerste radiokanaal een I-frame met N(R) = 2, N(S) = 3 en gezet poll-bit aan `DL1ABC`. De volledige notatie
staat onder [Monitor](page:monitor#line).

`F12` of **Monitor** in de kanaalbalk toont hem op volledige grootte, samen met de gehoorde stations.

## Statusbalk {#status}

Van links naar rechts:

| Veld | Betekenis |
|---|---|
| **Verbonden** | status van het kanaal, anders **Verbroken**, **Verbinden...** of **Verbreken...** |
| leeg | lopende overdracht of opname |
| `DL1ABC` | eigen roepnaam op dit kanaal |
| `DB0XYZ` | tegenstation |
| **Digi** | herkend stationstype |
| `T0` | opeenvolgende pogingen zonder antwoord (tries) |
| `U0` | nog niet bevestigde frames |
| `F3` | T1 (FRACK) in seconden |
| `M7` | maxframe |
| leeg | toestanden zoals `busy`, `rbusy`, `reject` of `polling` |

Loopt `T` op terwijl `U` niet daalt, dan blijven de bevestigingen van het tegenstation uit. Het verloop in de tijd toont de
[linkinspector](page:ax25#inspector).

## Computer en apparaten {#computer}

De naam rechts in de menubalk is de computer waarop Paxon werkt; «lokaal» staat voor je eigen computer. Het antennesymbool heeft een
groene stip als alle apparaten gereed zijn, anders een rode. Een klik opent de lijst met apparaten.

::: more
Bediening vanaf een andere computer: [Verdeling over twee computers](page:remote-overview).
:::
