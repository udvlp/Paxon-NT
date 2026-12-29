Mailboxes and digipeaters authenticate users and sysops with challenge-response methods, so that the password never goes over the air
in plain text. Paxon computes the response from the stored password.

## Sequence {#how}

After a command like `priv` or `sys` the remote station sends a challenge, here by BayCom:

```
DB0ABC> 3 7 1 12 5
```

It asks for the characters at positions 3, 7, 1, 12 and 5 of the password. Paxon sends them at once, embedded in a line of random
characters.

## Entering a password {#add}

1. Select the remote station under **Tools › Stations**.
2. On the page **Passwords**, click **Add**.
3. Choose your callsign. The SSID is ignored.
4. Choose **Type** and **Method**.
5. Enter the password; case and spaces are significant.

![A password for DB0XYZ](scene:station-password)

**Type**
:   **User** for logging in as a user, **Sysop** for the operator. If only one type is entered, its password is used for both.

**Method**
:   Determined by the remote station:

| Method | Challenge |
|---|---|
| `BayCom` | five positions in the password |
| `MD5` | a string in square brackets: `[1234567890]`; the response is the MD5 hash of string and password |
| `DieBox` | date and time of the last login; the password is a table of 1620 characters |

::: since 4.0.4067
The method `Winlink` is the login at an RMS gateway in terminal mode. After `login` the gateway sends three positions in the password,
each a digit:

```
Login [718]:
```

Paxon responds with the characters at positions 7, 1 and 8 and three random characters, all in random order. Enter the password of the
Winlink account at every gateway you use; the **Type** does not matter.

The line `;PQ:` in the greeting of the gateway is meant for mail programs like Winlink Express. Paxon does not respond to it.
:::

## Response window {#when}

Paxon responds only within the first 20 lines after connecting and within the three lines after a command of yours: `sys`, `sysop`, `priv`,
`pw`, `password`, `passwd`, `login` or `//sys`. A remote station therefore cannot request responses at any time it likes.

## Troubleshooting {#trouble}

Paxon does not respond
:   The password must be entered at the callsign of the remote station shown in the status bar, and for the callsign of yours in use.

The remote station refuses
:   Check the method and the exact spelling of the password.

::: warning
The passwords are stored unencrypted in the station database. Do not pass this file on. They go into a [backup](page:backup) only on
request, and encrypted.
:::
