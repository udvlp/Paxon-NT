A backup combines settings, station database, sounds and PGP keys of the stations in one file. It can be restored on every operating
system supported.

## Making a backup {#make}

![The dialog »Backup«](scene:backup)

1. Choose **File › Backup**.
2. Set what else to include:
    - **Include the texts of the channels**: contents of the consoles.
    - **Include passwords and keys, encrypted**: requires a password for the backup. Without this password only the credentials are lost,
      the other contents remain readable.
3. Click **Back up** and choose the location.

Without the second option the backup contains no passwords.

::: since 4.0.4069
With a built-in mailbox there is also **Include the messages of the BBS**. Messages of others do not belong in the hands of third parties.
:::

## Restoring a backup {#restore}

1. Choose **File › Backup** and click **Restore**.
2. Choose the file. Paxon shows its date and contents.
3. If asked, enter the password of the backup and click **Open**.
4. Choose the parts to take over and click **Restore**.

Paxon ends all connections and restarts. The previous state is kept with its passwords in the folder `Backups` beside the settings and can
be restored the same way.

The keys with which other computers connect to this one are a choice of their own. Take them over only if the computer replaces the one
backed up; two computers with the same keys disturb each other.

::: tip
After moving to another computer, check the serial ports and sound cards under **Tools › Settings › Devices**; their names usually
change.
:::

## Diagnosis package {#diagnosis}

The **Diagnosis package** in the same dialog contains logs, versions, names and sizes of Paxon's files and the settings without passwords
and keys, but with callsigns and addresses. Pass it on selectively only.

## Data folder {#folders}

| System | Folder |
|---|---|
| Linux | `~/.config/paxon` |
| macOS | `~/Library/Application Support/Paxon` |
| Windows | `%APPDATA%\Paxon` |

Quit Paxon before changing files in it by hand. The contents are described under [Folders and files](page:reference#files).
