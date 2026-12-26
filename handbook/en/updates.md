Paxon tells you when there is a new version and installs it at once if you like. Your settings, stations and texts stay as
they are.

## Having it look by itself {#automatic}

At the first start Paxon asks whether it may look at every start and then hourly. You can change that under
**Tools › Settings › Advanced** with **Regularly look for a new version of Paxon**.

For that Paxon asks GitHub, where the versions are kept. GitHub learns your IP address and your version of Paxon, nothing
else.

## Looking now {#now}

1. Choose **Info › Check for updates**.
2. If there is something new, click **Yes**.
3. Paxon downloads the new version, exits, installs it and starts again. Connections are ended by that.

Depending on the package the last step is a little different:

| Installed with | What happens |
|---|---|
| Windows installer, macOS, AppImage | Paxon does everything itself |
| Linux packages | your system asks for your password |
| ZIP or tar.gz | the page for downloading opens, you have to unpack it yourself |

## What is new? {#whats-new}

All changes are on the page of the [versions](https://github.com/udvlp/Paxon-NT/blob/main/CHANGELOG.md). **Info › About** shows
which one you have.

## It does not work? {#trouble}

“The search for a new version failed”
:   Mostly there is no Internet at the moment, or a firewall does not let Paxon out. Paxon tries again later.

“Paxon NT … could not be downloaded”
:   Try again, or download the package by hand and [install](page:install) it over the old one.
