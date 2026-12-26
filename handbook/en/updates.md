Paxon can check GitHub for new versions and install them. Settings and data are kept.

## Automatic check {#automatic}

If you agreed at the first start, Paxon checks at every start and hourly after that. The setting is called
**Regularly look for a new version of Paxon** and is under **Tools › Settings › Advanced**.

Only the IP address and the program version are transmitted.

## Manual check {#now}

1. Choose **Info › Check for updates**.
2. Confirm the installation of a version found with **Yes**.
3. Paxon downloads it, verifies the checksum, installs it and restarts. Existing connections are ended.

| Package | Installation |
|---|---|
| Windows installer, macOS, AppImage | by Paxon |
| Linux packages | by Paxon, after entering the administrator password |
| ZIP, `tar.gz` | by hand; Paxon opens the download page |

## Changes {#whats-new}

All changes are in the [changelog](https://github.com/udvlp/Paxon-NT/blob/main/CHANGELOG.md). **Info › About** shows the installed
version.

## Troubleshooting {#trouble}

»The search for a new version failed«
:   No connection to GitHub, because of missing Internet access or a firewall for example. Paxon repeats the check.

»Paxon NT … could not be downloaded«
:   Download the package by hand and [install](page:install) it over the existing version.
