Paxon keeps a database of the stations you deal with. It holds their names, what they are, and what should be different
for them than for the others.

![The station database with the entry DB0XYZ](scene:stations)

## Entering a station {#add}

1. Choose **Tools › Stations** or the button **Stations** on the toolbar.
2. Below the list, click **Add** and enter the callsign.
3. Fill in on the right what you need. All of it is optional and applies at once.

The callsign without SSID stands for all SSIDs of the station. If `DL2ABC-7` has an entry of its own, only that one goes
for this SSID.

## Name, type, notes {#general}

**Name**
:   It replaces `%n` in your [greeting](page:incoming#greeting) and is in the hint when you hold the mouse on the callsign
    in the console. Callers can enter it themselves with `//name`.

**Type**
:   What kind of station it is: **Terminal**, **BBS**, **Node**, **Convers** or **Cluster**. With **Automatic** Paxon
    recognizes it by the first lines. It decides whether [remote commands](page:remote-commands) are carried out and
    whether files are [received by themselves](page:receive-files). If Paxon gets it wrong, set the type here.

**Notes**
:   What you want to remember: frequency, operator, useful commands.

**Firewall**
:   Whether this station may call you, see [Being called](page:incoming#per-station).

## Texts, sounds and rights of its own {#own}

You know the other pages from the settings. Here they go for this one station only:

- **Passwords**: logins that Paxon answers for you, see [Passwords](page:passwords).
- **Texts**: a greeting and a farewell of its own. If you leave **Send default text first** ticked, the general text goes
  out first, then this one.
- **Remote**: which commands this station may use with you.
- **Sounds**: a sound of its own, for the call of a friend perhaps. Tick **Custom sound** for that.

What you do not change stays as in the settings.

## Removing and taking along {#remove}

**Delete** removes the selected station with all that is entered for it; Paxon asks first. The database is in every
[backup](page:backup), that is how it gets to another computer. From Paxon 3 it is taken over at the first start.
