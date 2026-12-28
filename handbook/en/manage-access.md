The laptop keeps a list of the computers it works with; the radio computer keeps a list of the computers it admits.

## List of computers {#list}

**Manage** at the end of the list in the menu bar opens the dialog **Manage computers**.

![The dialog »Manage computers«](scene:manage-computers)

- **Short name** changes the name in the menu bar.
- **Move up** and **Move down** set the order.
- **Remove** deletes the entry and its key from the laptop. On the radio computer the access remains until it is blocked there.
- **Change access** replaces address, key and relay.

## Changing the access {#change}

Necessary after a new key, a new address or when the relay is switched on later:

1. Select the computer and click **Change access**.
2. Paste the new access line or change the entries under **By hand**.
3. Click **OK**. Paxon tests the connection; if the radio computer cannot be reached, **Apply anyway** saves the access untested.
4. Close **Manage computers** with **OK**.

If the change concerns the computer in use, it takes effect at the next start of Paxon.

## Allowed computers {#allowed}

On the radio computer, **Reachable from other computers** shows every access granted under **Allowed computers**, with the date of the last
connection.

- **Block** disconnects the computer at once and invalidates its key, at the relay as well.
- **Allow a computer** with an existing name creates a new key; the old one becomes invalid.

Use a name of its own for every computer; case does not matter. A lost device can then be blocked without renewing the other accesses.

::: since 4.0.4061
**Reachable from other computers** also opens from the laptop while it works with the radio computer, whose name is in the title. Network
address, relay, KISS and AGWPE server and the allowed computers are then those of the radio computer. Every allowed computer can allow
further ones and block others. After losing a device, therefore check the list for unknown entries.

Paxon asks before the laptop shuts itself out:

- The network address or the relay it is connected through is changed or switched off.
- Paxon on the radio computer is to end with the last window or at once.
- Its own access is blocked or gets a new key.

The core on the radio computer needs at least version 4.0.4061 for computers to be allowed and blocked from the laptop. Services are set up
at the radio computer itself.
:::

## Versions {#versions}

Window and core exchange their versions when they connect. Different versions work together as long as the protocol matches. Otherwise Paxon
names both versions and the side to be updated. The window offers devices of a newer kind only if the core knows them; an older window does
not show them.

| Core on the radio computer | Procedure |
|---|---|
| older than the window | Paxon offers to update the other side |
| newer than the window | [update Paxon on the laptop](page:updates) |

## Updating the other side {#update}

With an older core, a highlighted button with »Core« and the version of the laptop appears in the menu bar, to the left of the computer. A
click on it updates the other side. »Update …« in the list of computers does the same.

The radio computer downloads the version running on the laptop from GitHub, verifies the checksum, installs it and restarts. It cannot be
reached for a few minutes; it then resumes radio connections.

::: since 4.0.4066
While the other side is installing, the button is grey.
:::

| Installation on the radio computer | Update from the laptop |
|---|---|
| Linux packages, core as a service of the computer | yes |
| Linux packages, other modes | no; package manager of the radio computer |
| AppImage, macOS | yes |
| Windows, core as a service of the computer | yes |
| Windows installer, other modes | only while a window is open on the radio computer |
| ZIP, `tar.gz` | no |

## Troubleshooting {#trouble}

»Paxon on … cannot update itself«
:   The message names the reason, usually the kind of installation according to the table above. Update the radio computer by hand.

»… the service PaxonCoreUpdate is missing«
:   The Windows service was set up by an older version. Run `paxon-core --install-service --system` on the radio computer as administrator.

»… already has this or a newer version«
:   The update has already been made. Paxon connects again once the core has restarted.
