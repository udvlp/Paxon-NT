Paxon accepts connections to all your callsigns. This page covers the sequence, filtering by callsign and the greeting.

## Sequence {#what-happens}

An incoming connection takes the next free channel. Paxon plays the sound set for it, shows a notification if it is in the background,
and sends the greeting.

If no channel is free, Paxon tells the caller so and disconnects. Outgoing connections need a free channel too; the number of channels
is under **Tools › Settings › General**.

## Accept, ignore, reject {#firewall}

On the same page, **Incoming connections** in the section **Firewall** sets the general behaviour:

![The page »General« of the settings](scene:incoming)

| Setting | Behaviour |
|---|---|
| **accept** | the connection is accepted (preset) |
| **ignore** | no answer; the caller runs into the timeout |
| **reject** | answer with `DM`, the caller gets »Busy« |

Filtering is by callsign only, independent of the firewall of the operating system.

## Exceptions for single stations {#per-station}

An entry in the station database takes precedence over the general setting.

1. Under **Tools › Stations**, select the station or create it with **Add**.
2. On the page **General**, enable **Firewall**.
3. Choose the behaviour below it.

An entry without SSID applies to all SSIDs that have no entry of their own. This allows you, for example, to reject in general and
admit selected stations only.

## Greeting {#greeting}

The text **Connect text** under **Tools › Settings › Texts** is sent once the connection is up. `%n` stands for the name in the
[station database](page:stations), or else for the callsign.

```
Hello %n, this is Anna in Example Town, JO40. Ring me with //ring
```

**Connect text (away)** is sent while Paxon runs in the background and no window, not even one on another computer, and no Paxon Remote is
connected. If it is empty, the normal greeting is used then too.

## Remote commands {#remote}

With commands like `//help` or `//ring` the caller can retrieve information or call you to the computer. Which commands are allowed is
under [Remote commands](page:remote-commands).

::: tip
A sound of its own for a particular station is set under **Tools › Stations** on the page **Sounds**.
:::
