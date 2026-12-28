At the first start, language and update check are to be decided, then the callsign and at least one [device](page:choose-device).

## Language {#language}

Paxon takes the language of the system if it is German or English, and otherwise asks for one of seven: Dutch, English, French, German,
Italian, Portuguese and Spanish. It can be changed under **Tools › Language** without a restart. Paxon also uses it for its
texts to stations, such as answers to [remote commands](page:remote-commands); the [station database](page:stations#general) sets
another one for individual stations.
On Linux the locale `C` counts as English, also when none is set.

## Check for new versions {#consent}

With your consent Paxon asks GitHub for the latest version at every start and hourly after that. Only the IP address and the program
version are transmitted. Without consent Paxon only asks when you choose **Info › Check for updates**; the setting is under **Tools ›
Settings › Advanced**.

::: since 4.0.4066
The question is shown at the first start in a band above the console until it is answered with **Yes** or **No**.

![The question for your consent](scene:update-question)
:::

## Own callsigns {#callsign}

1. Choose **Tools › Settings**, page **General**.
2. Under **Own callsigns**, click **Add**.
3. Enter the callsign without SSID under **Callsign**, for example `DL1ABC`.
4. Under **SSIDs**, tick the SSIDs Paxon may use.
5. Confirm with **OK**, then the settings as well.

![Your own callsign with three SSIDs](scene:own-callsign)

Paxon calls under these callsigns and accepts connections to them.

## SSIDs {#ssid}

The SSID (0 to 15) is part of the AX.25 address and distinguishes several stations under one callsign. `DL1ABC` and `DL1ABC-0` are
the same address.

A connection is identified by radio channel, source and destination callsign. Several simultaneous connections to the same remote
station therefore need different SSIDs of your own. Other programs under your callsign on the same channel, for APRS for example, need
an SSID of their own too.
