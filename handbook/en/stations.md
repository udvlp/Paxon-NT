For every remote station the station database holds name, type and notes, and settings that differ from the general ones.

![The station database with the entry DB0XYZ](scene:stations)

## Creating entries {#add}

1. Choose **Tools › Stations** or **Stations** on the toolbar.
2. Click **Add** and enter the callsign.
3. Fill in the details on the right; they apply at once.

An entry without SSID applies to all SSIDs of the callsign unless an SSID has an entry of its own.

::: since 4.0.4062
With a connection on the active channel, the entry of the remote station is selected when the window opens. If it has none, **Add**
starts with its callsign filled in.
:::

## Name, type, notes {#general}

**Name**
:   Replaces `%n` in [texts](page:texts#placeholders) and appears in the tooltip of the callsign in the console. The remote station can
    enter it itself with `//name`.

**Type**
:   **Terminal**, **BBS**, **Node**, **Convers** or **Cluster**. With **Automatic**, Paxon derives it from the first lines. The type
    decides whether [remote commands](page:remote-commands) are carried out and files
    [received automatically](page:receive-files#automatic). If the detection is wrong, set it here.

**Notes**
:   Free text, such as frequency, operator and commands.

**Firewall**
:   What happens to connections from this station, see [Incoming connections](page:incoming#per-station).

**Language**
:   The language in which Paxon sends its texts to this station: greeting and farewell, as long as they have not been changed, and
    answers to [remote commands](page:remote-commands). **Like Paxon** is the language of the program. Your own texts stay as they
    are.

::: since 4.0.4069
Another **Type** takes effect at once, also for an existing connection with exactly this callsign.
:::

## Differing settings {#own}

The other pages correspond to those of the general settings, but apply to this station only:

- **Passwords**: logins Paxon answers, see [Passwords](page:passwords).
- **Texts**: greeting and farewell of its own. With **Send default text first**, the general text is sent first.
- **Remote**: commands allowed.
- **Sounds**: with **Custom sound**, different sounds, when it connects for example.

## Removing entries {#remove}

**Delete** removes the station with all its details after a confirmation. The database is part of every [backup](page:backup).
