Others can call you as well: as long as Paxon runs and your callsign is entered, it accepts connections. Here you read
what the caller sees then, and how you decide who gets through.

## What happens {#what-happens}

When somebody calls you, Paxon accepts and puts the connection on the next free channel. It plays a sound, and if Paxon is
not in front, your system shows a notification. The caller gets your greeting; after that you write with them as on any
connection.

If no channel is free, Paxon tells the caller so and disconnects. Connections you make yourself need a free channel too;
if there is much traffic, set more of them under **Tools › Settings › General**.

## Accept, ignore, reject {#firewall}

On the same page, under **Firewall**, is the field **Incoming connections**:

![The page »General« of the settings](scene:incoming)

| Setting | What the caller notices |
|---|---|
| **accept** | They are connected. This is the setting at first. |
| **ignore** | Nothing. Their program tries for a while and gives up. |
| **reject** | They get a »Busy« at once. |

This has nothing to do with the firewall of your operating system: it is only about callsigns.

## Exceptions for single stations {#per-station}

A station can have a rule of its own. It takes precedence over the general one.

1. Choose **Tools › Stations** and the station on the left. If it is missing, **Add** enters it.
2. On the page **General**, tick **Firewall**.
3. Below it, choose what happens to its calls.

An entry without SSID, that is `DL2ABC`, goes for all SSIDs of that station as long as `DL2ABC-7` has no entry of its own.
That way you can reject everybody and accept only your friends, or the other way round.

## The greeting {#greeting}

Under **Tools › Settings › Texts** you choose the text **Connect text** at the top and write what every caller reads first.
Keep it short, on the air every line takes time. Paxon puts the name of the caller in for `%n` if they are in your
[station database](page:stations), otherwise their callsign.

```
Hello %n, this is Anna in Example Town. Ring me with //ring
```

The text **Connect text (away)** goes out while Paxon runs without a window in the background. If you leave it empty, the
normal greeting is used then too.

## What callers can do {#remote}

With lines like `//help` or `//ring` a caller can ask Paxon itself for something or call you to the computer. You decide
what is allowed: [Remote commands](page:remote-commands).

::: tip
A sound of its own for the call of a certain friend? Set it at their entry under **Tools › Stations** on the page
**Sounds**.
:::
