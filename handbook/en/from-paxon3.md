Paxon NT continues Paxon 3. It looks like it, reads its settings and can be installed beside it. At its first start on
Windows it takes everything over by itself.

## What is taken over {#taken}

- your callsigns, channels, display and colours, monitor,
- devices with their settings,
- folders, texts, remote commands and sounds,
- the station database with names, passwords and notes,
- window positions and the stations called last.

Nothing changes in Paxon 3. You can go on using it, only not both on the same TNC at the same time. What you change in
Paxon 3 after that first start does not come over any more.

## To another computer {#other-system}

For a new PC, a Mac or Linux you take everything along in a backup:

1. Install Paxon NT on the old computer and start it once. It takes everything over from Paxon 3.
2. Make a backup there with **File › Backup**, with the passwords.
3. Restore it on the new computer. Both are described step by step under [Backup and moving](page:backup).

Then check the ports under **Tools › Settings › Devices**: on Linux, `COM3` becomes `/dev/ttyUSB0`, for example.

If Paxon NT cannot be started on the old computer, an export from the registry will do as well; the station database is
not in it. With `regedit` export the key `HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon` as `paxon3.reg`, and start Paxon
on the new computer in a terminal with `paxon --import-reg paxon3.reg`. On Windows write the whole path in place of
`paxon`: `"C:\Program Files\Paxon\paxon.exe"`.

## What is different {#different}

| In Paxon 3 | In Paxon NT |
|---|---|
| Windows only | Windows, macOS and Linux |
| sound card only with an extra program | [Sound card as a modem](page:soundmodem) built in |
| settings in the registry | files in a folder, see [Backup and moving](page:backup) |
| one font in fixed sizes | a smooth font from 75 to 300 %, the old one is still there |
| Windows-1252 | UTF-8 as well, switchable for each connection |

Also new are the [list of the stations heard](page:heard-follow), following the connections of others,
[beacon and APRS](page:beacon-aprs), shrinking pictures when [sending](page:send-files), and YAPP.

::: tip
You do not like the modern font? Clear the check mark **Modern font** under **Tools › Settings › Display**, and the text
looks as it did in Paxon 3.
:::

## Next {#next}

See whether the antenna symbol at the right end of the menu bar has a green dot. Then you go on as you are used to;
[the window at a glance](page:main-window) is a short tour.
