Paxon @VERSION@ - Packet-Radio-Terminal (Rust version)
=========================================================

Paxon is a packet-radio terminal: AX.25 connections over AXUDP, KISS, 6PACK and
host-mode TNCs. It is written in Rust, looks like a Windows 11 program and runs on
Linux, macOS and Windows.

Start
-----
Windows:  paxon.exe
Linux:    ./paxon       (./install.sh adds a menu entry for the current user)
macOS:    Paxon.app

paxon-core is the core: ports and connections, without windows. The window starts
it; "paxon-core --install-service" sets it up as a service that runs without a
window (macOS: Paxon.app/Contents/MacOS/paxon-core), and "paxon-core --setup-core"
does that too and asks how windows on other computers reach it.

Settings are stored in a file (paxon.toml), window positions and other values the
program keeps for itself next to it (state.toml). At the first start the settings of an
earlier Paxon (Delphi) are taken over from the Windows registry where present.
"paxon --config <file>" uses another settings file (test.toml: with test.state.toml).

Fonts
-----
Dialogs and menus use Segoe UI 9 where the system has it (Windows), otherwise
Selawik, Microsoft's open stand-in for Segoe UI, built into the program
(SIL Open Font License, see Selawik-LICENSE.txt).
The console fonts are built into the program too: Paxon.fon and Paxon Modern,
IBM Plex Mono with alternate forms of g, sharp s, # and l (the "modern font"
of the display settings).

License
-------
MIT License, see LICENSE.md. Copyright (c) 1996-2027 Ulf Haueisen.
Paxon Modern (IBM Plex Mono): SIL Open Font License 1.1, see
IBMPlexMono-LICENSE.txt.
Copyright (c) 2017 IBM Corp.
Selawik (the dialog font on macOS and Linux): SIL Open Font License 1.1, see
Selawik-LICENSE.txt.
Copyright (c) 2015 Microsoft Corporation, with Reserved Font Name Selawik.
