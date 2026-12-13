Paxon @VERSION@ - Packet-Radio-Terminal (Rust version)
=========================================================

Paxon is a packet-radio terminal: AX.25 connections over AXUDP, KISS, 6PACK and
host-mode TNCs. It is written in Rust, looks like a Windows 11 program and runs on
Windows, macOS and Linux.

Start
-----
Windows:  paxon.exe
Linux:    ./paxon       (./install.sh adds a menu entry for the current user)
macOS:    Paxon.app

Settings are stored in a file (paxon.toml), window positions and other values the
program keeps for itself next to it (state.toml). At the first start the settings of an
earlier Paxon (Delphi) are taken over from the Windows registry where present.
"paxon --config <file>" uses another settings file (test.toml: with test.state.toml).

Fonts
-----
The dialogs use Tahoma. Windows and macOS have it. On Linux the system's Tahoma
is used if installed (e.g. from Wine); otherwise the package ships Wine's
metric-compatible Tahoma in the "fonts" directory (LGPL, see fonts/README.txt).
The console fonts are built into the program: Paxon.fon and Paxon Modern, IBM
Plex Mono with alternate forms of g, sharp s, # and l (the "modern font" of
the display settings).

License
-------
MIT License, see LICENSE.md. Copyright (c) 1996-2026 Ulf Haueisen.
Paxon Modern (IBM Plex Mono): SIL Open Font License 1.1, see
IBMPlexMono-LICENSE.txt.
Copyright (c) 2017 IBM Corp.
