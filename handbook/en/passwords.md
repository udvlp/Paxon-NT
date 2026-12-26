Some mailboxes and digipeaters want to know whether it is really you. A password in plain text could be read by everybody on
the air. So they ask a question that only somebody who knows the password can answer. Paxon works out the answer for you.

## What it looks like {#how}

You enter `priv` or `sys`, for example, and the other station sends numbers:

```
DB0ABC> 3 7 1 12 5
```

They mean the third, seventh, first, twelfth and fifth character of your password. If Paxon knows it, it sends the answer at
once, hidden in a line of random characters. Those who listen cannot do anything with it, and next time the numbers are
different.

## Entering a password {#add}

1. Choose **Tools › Stations** and the mailbox or digipeater on the left.
2. On the page **Passwords**, click **Add**.
3. Choose your callsign. The SSID does not matter.
4. Choose **Type** and **Method** as described below.
5. Copy the password exactly as you got it, with upper and lower case, and click **OK**.

![A password for DB0XYZ](scene:station-password)

**Type**
:   **User** for your login as an ordinary user, **Sysop** for that of the operator. If you have entered only one of them,
    Paxon takes it for both.

**Method**
:   The calculation the other station expects. Its operator knows:

| Method | The other station sends |
|---|---|
| `BayCom` | five numbers, as in the example above |
| `MD5` | a string in square brackets: `[1234567890]` |
| `DieBox` | date and time of your last login; the password is a long table of 1620 characters |

## When Paxon answers {#when}

Only when a question is to be expected: in the first 20 lines after connecting, and in the three lines after a command like
`sys`, `priv`, `pw` or `password`. So nobody can coax an answer out of you later in a conversation.

## It does not work? {#trouble}

Paxon does not answer at all
:   See whether the password is entered at the right callsign: at that of the other station as the status bar shows it, and
    for your own one that you are connected with.

The other station refuses
:   Mostly the method is wrong, or a character of the password. Spaces at the beginning and the end count.

::: warning
The passwords are readable in the station database on your computer. Do not pass that file on. They only go into a
[backup](page:backup) if you want them to, and then encrypted.
:::
