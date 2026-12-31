Font, colours, sounds and notifications apply to the window and are independent of devices and connections.

## Font and colours {#display}

**Tools › Settings › Display**:

![The page »Display« of the settings](scene:display)

**Font size**
:   75 to 300 percent for console, input area and monitor, also with `Ctrl` and `+` or `-`.

**Modern font**
:   Scalable font; without the check mark the bitmap font of Paxon 3.

**Appearance**
:   **Light**, **Dark** or **Like the system**.

The colours can be set separately for **Output**, **Input** and **Monitor**; **Preview** shows the result. **Default colors** restores the
presets.

## Toolbar {#toolbar}

**View › Toolbar** sets the captions: **Text on right**, **Text below** or **Icons only**.

## Sounds {#sounds}

**Tools › Settings › Sounds**:

![The page »Sounds« of the settings](scene:sounds)

1. Under **Event**, choose the occasion, »Connection: Connected (incoming)« for example.
2. Choose the **Sound**: **None**, **PC speaker** or **Wave file**.

The assignment of all sounds is a **Scheme**, which can be stored and exchanged with **Save** and **Load**. Sounds that differ per
station are in the [station database](page:stations#own).

## Notifications {#notifications}

**When Paxon is not in front** on the same page enables a notification of the operating system for each event:
connections, disconnects, link failures, `//ring`, received text and file transfers. It is preset for incoming connections and for
`//ring`. A click on it brings up the channel.

Linux needs the notification daemon of the desktop; macOS asks once whether Paxon may show notifications.

No notification appears
:   Check the permission for Paxon and the mode »Do not disturb« in the system settings.

## Screen readers {#screen-reader}

::: since 4.0.4070
The window and all dialogs can be read and operated with a screen reader: through AT-SPI on Linux, with VoiceOver on macOS, through
UI Automation on Windows, for example with NVDA or Narrator. While Paxon is in front it reads out new text of the channel shown, but
not the monitor. There is nothing to enable in Paxon. It does not work in the browser.
:::
