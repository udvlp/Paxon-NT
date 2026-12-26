A backup is one single file with everything you have set up in Paxon. You need it for the day the disk dies, and for moving to
a new computer, also from Windows to the Mac or Linux.

## Making a backup {#make}

![The dialog »Backup«](scene:backup)

1. Choose **File › Backup**.
2. Decide what is to go in besides the settings, the stations, the sounds and the PGP keys of the stations:
    - **Include the texts of the channels**: everything that is in the consoles.
    - **Include passwords and keys, encrypted**: then you enter a password for the backup. If you forget it, the passwords in
      it are lost, the rest is not.
3. Click **Back up** and choose where to. Better not on the same disk.

Without the second check mark the passwords are missing from the backup altogether.

## Restoring {#restore}

1. Install Paxon on the new computer and start it.
2. Choose **File › Backup** and click **Restore**.
3. Choose the file. Paxon shows when it was made and what it contains.
4. Enter the password of the backup and click **Open** if there are passwords in it.
5. Tick what you want to take over and click **Restore**.

Paxon ends all connections, starts again and is as it was in the backup. What was there before is in the folder `Backups`
beside your settings and can be brought back the same way.

::: tip
After moving, check **Tools › Settings › Devices**: serial ports and sound cards mostly have other names on the new computer.
:::

## The diagnosis package {#diagnosis}

If you are looking for a fault with somebody, the **Diagnosis package** in the same dialog helps: the logs of Paxon and your
settings, without passwords and keys. Callsigns and addresses are in it; so only send it to people you want to see them.

## Where the files are {#folders}

| System | Folder |
|---|---|
| Windows | `%APPDATA%\Paxon` |
| macOS | `~/Library/Application Support/Paxon` |
| Linux | `~/.config/paxon` |

You need not do anything there by hand. If you do change something one day, exit Paxon first.
