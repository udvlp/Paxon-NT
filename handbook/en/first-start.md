At its first start Paxon asks two things at most. Then you enter your callsign, and Paxon is ready for the link to your
radio.

## The language {#language}

Paxon takes the language of your system if it is German or English. Otherwise a list with seven languages opens: choose
one and click **OK**.

You can change it at any time under **Tools › Language**; it applies at once. With the check mark
**Also for texts to stations** Paxon answers other stations in this language too, for example to
[remote commands](page:remote-commands).

## The question about new versions {#consent}

Then Paxon asks whether it may look for new versions. If you say yes, it looks at GitHub at every start and every hour
after that. GitHub learns your IP address and the version of Paxon, nothing else. Nothing is installed unless you agree
once more.

You can change that later under **Tools › Settings › Advanced**. With no, Paxon never goes to the internet by itself.

## Your callsign {#callsign}

1. Choose **Tools › Settings**. The dialog begins with the page **General**.
2. Under **Own callsigns**, click **Add**.
3. Enter your callsign under **Callsign**, without any suffix: `DL1ABC`.
4. Under **SSIDs**, tick the numbers you want to use. For a start `-0` is enough.
5. Click **OK**, and **OK** again in the dialog of the settings.

![Your own callsign with three SSIDs](scene:own-callsign)

Now Paxon offers your callsign when you connect, and others can call you under it.

## What is an SSID? {#ssid}

A number from 0 to 15 after the callsign. It tells several stations of the same operator apart: `DL1ABC` at home,
`DL1ABC-7` on the road. The 0 is not written; `DL1ABC` and `DL1ABC-0` are the same.

With several SSIDs you can reach the same digipeater several times at once, because it tells the connections apart by
your callsign. For a start you do not need that. If you already use your callsign in another program, for APRS perhaps,
give Paxon a different SSID.

## Next {#next}

Paxon knows you now. Next it needs the way to your radio: [Which device?](page:choose-device)
