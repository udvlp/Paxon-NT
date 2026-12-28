Paxon can check GitHub for new versions and install them. Settings and data are kept.

## Automatic check {#automatic}

If you agreed at the first start, Paxon checks at every start and hourly after that. The setting is called
**Regularly look for a new version of Paxon** and is under **Tools › Settings › Advanced**.

The request goes to `api.github.com`. GitHub learns the IP address, the time and the program version (`User-Agent: Paxon-NT/…`), nothing
else.

A new version appears as a highlighted button with its number in the menu bar, to the left of the computer. A click on it downloads and
installs it and restarts Paxon. It then resumes existing connections. With ZIP and `tar.gz` the click opens the download page.

## Manual check {#now}

The manual check asks GitHub even if the automatic one is switched off.

1. Choose **Info › Check for updates**.
2. Confirm the installation of a version found with **Yes**.
3. Paxon downloads it, installs it and restarts. It then resumes existing connections as after
   [exiting](page:connecting#quit).

| Package | Installation |
|---|---|
| Windows installer | by Paxon; Windows asks for administrator rights |
| macOS, AppImage | by Paxon |
| Linux packages | by Paxon, after entering the administrator password |
| ZIP, `tar.gz` | by hand; Paxon opens the download page |

## Verification of the download {#check}

The package and `SHA256SUMS.txt` come from the same release on GitHub. It is installed only if the checksum matches, on Windows also only
with a valid signature by the publisher of the installed program.

*Linux packages*
:   The system asks for the password through `pkexec`. `paxon-core` then downloads the packages `paxon-core` and `paxon` as root, verifies
    them and installs them with the package manager. Paxon asks before it restarts.

*AppImage*
:   If the file is named as in the release (`Paxon-<version>-x86_64.AppImage`), the new one has its name from the release too. A renamed
    one keeps its name.

If Paxon runs in the background or without a window, that part is replaced and restarted as well.

## Changes {#whats-new}

All changes are in the [changelog](https://github.com/udvlp/Paxon-NT/blob/main/CHANGELOG.md). **Info › About** shows the installed
version.

## Troubleshooting {#trouble}

»The search for a new version failed«
:   No connection to GitHub, because of missing Internet access or a firewall for example. Paxon repeats the check.

»Paxon NT … cannot be installed from here, because …«
:   On Linux, `pkexec` is missing, or a polkit agent in the session that asks for the password. Install the packages by hand.

»Paxon NT … could not be downloaded«
:   Download the package by hand and [install](page:install) it over the existing version.
