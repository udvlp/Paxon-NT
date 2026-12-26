Paxon NT succeeds Paxon 3 and can be installed alongside it. At its first start on Windows it takes over its settings and station
database.

## Data taken over {#taken}

- own callsigns, channels, display, colours and monitor filters,
- devices with their parameters,
- folders, texts, remote commands and sounds,
- the station database with names, passwords and notes,
- window positions and stations called last.

This happens once; Paxon 3 is not changed by it. Later changes there are no longer transferred. The two programs cannot use the same
serial port at the same time.

## Moving to another computer {#other-system}

1. Install Paxon NT on the old computer and start it once, so that it takes over the data of Paxon 3.
2. Make a backup with **File › Backup**, including the passwords.
3. Restore it on the new computer, see [Backup and moving](page:backup).

Then check the ports under **Tools › Settings › Devices**: on Linux, `COM3` becomes `/dev/ttyUSB0`, for example.

If Paxon NT does not run on the old computer, export the key `HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon` with `regedit` as
`paxon3.reg` and import it on the new computer with `paxon --import-reg paxon3.reg`, on Windows with the full path
`"C:\Program Files\Paxon\paxon.exe"`. The station database is not included in this export.

## Differences {#different}

| Paxon 3 | Paxon NT |
|---|---|
| Windows only | Linux, macOS and Windows |
| sound card only through an additional program | integrated [soundmodem](page:soundmodem) with FX.25 and IL2P |
| settings in the registry | TOML files, see [Folders and files](page:reference#files) |
| bitmap font in fixed sizes | scalable font from 75 to 300 %, bitmap font still available |
| Windows-1252 | UTF-8 as well, selectable per connection |

Also new are the [list of the stations heard](page:heard-follow), following the connections of others,
[beacon and APRS](page:beacon-aprs), the [link inspector](page:ax25#inspector), shrinking pictures when
[sending](page:send-files), and YAPP.

::: tip
For the bitmap font of Paxon 3, clear the check mark **Modern font** under **Tools › Settings › Display**.
:::
