[Deutsch](README.de.md)

# Paxon NT – Packet Radio Terminal

Paxon NT is a packet radio terminal for Linux, macOS and Windows, written in Rust. It fully
replaces [Paxon 3.20](https://github.com/udvlp/Paxon), its predecessor for Windows, written in
Delphi 7 since 1996. It keeps Paxon's features, settings and files, and on every system it
looks like Paxon on Windows 11. New is PaxNet, a node (digipeater) with FlexNet, NET/ROM and
convers, which also runs on a Raspberry Pi or a server without a desktop
([PAXNET.md](PAXNET.md)).

The [manual](https://paxon.app/en/manual/) leads from the installation to the first connection
and explains every part of the program. What is new in each version is in the
[changelog](CHANGELOG.md).

<img src="resources/screenshots/main-en.png" width="700"
  alt="The main window of Paxon NT: a connection to a node, the input area, the channel bar and the monitor">

* **Version:** 4.0.4072 (continues Paxon 3.20)
* **Platforms:** Windows (x64; Windows 7 SP1 and later as a 32-bit build), macOS (universal),
  Linux (x64, arm64, 32-bit x86 and 32-bit ARM); no administrator rights needed
* **Language:** Rust, own widget layer drawn in software (same pixels on every system)
* **License:** [MIT](LICENSE.md)

The user interface is available in German, English, French, Spanish, Italian, Portuguese and Dutch.

Releases for Windows (x64, and Windows 7 32-bit x86: installer and `.zip`), macOS (universal
`.dmg`) and Linux (x64 and arm64: `.deb`, `.rpm`, Arch package, AppImage and `.tar.gz`; 32-bit
x86 (i686, Debian i386) and 32-bit ARM (armv7, Debian armhf from Debian 13 / Raspberry Pi OS
trixie on): `.deb` and `.tar.gz`) are on the [releases page](https://github.com/udvlp/Paxon-NT/releases). On macOS, Homebrew installs it
from the tap `udvlp/tap`: `brew install --cask udvlp/tap/paxon`.

---

## Features

The [manual](https://paxon.app/hb/en/index) describes each of them in full.

**Connections**

* [Several connections at once](https://paxon.app/hb/en/connecting), each with a channel of its own,
  over all devices at the same time, under several own callsigns with SSIDs
* [Station database](https://paxon.app/hb/en/stations) with notes and texts per station,
  [passwords](https://paxon.app/hb/en/passwords) with automatic response
* [Monitor](https://paxon.app/hb/en/monitor) with filter, readable NET/ROM, FlexNet and APRS frames
  and a recording for Wireshark
* [Stations heard](https://paxon.app/hb/en/heard-follow) with path and level; connections of others
  can be followed as a conversation
* [Beacons](https://paxon.app/hb/en/beacon-aprs), once or repeated, also as APRS position
* [Remote commands](https://paxon.app/hb/en/remote-commands) for other stations, with sysop login, and
  [texts](https://paxon.app/hb/en/texts) for greeting, info and absence
* [Latin-1 and UTF-8](https://paxon.app/hb/en/reading-writing), recognised on receiving, and
  compression of the text on a connection
* [KISS and AGWPE server](https://paxon.app/hb/en/other-programs): other programs, such as those for
  APRS, use Paxon's devices
* [Scripts and AI agents](https://paxon.app/hb/en/scripts) operate the running Paxon: `paxon-core --api`
  with a line of JSON per call, `--mcp` as a server of the Model Context Protocol

**File transfer and PGP**

* [Sending](https://paxon.app/hb/en/send-files) with AutoBIN, DIDADIT, YAPP, 7Plus, GoText or as text:
  queue, splitting, ZIP, smaller pictures, drag and drop
* [Receiving](https://paxon.app/hb/en/receive-files) with resuming, and
  [7Plus](https://paxon.app/hb/en/seven-plus) with decoding, repair and correction files
* [PGP signatures](https://paxon.app/hb/en/pgp) of text with GnuPG

**Devices**

| Device | |
|---|---|
| [Soundmodem](https://paxon.app/hb/en/soundmodem) | the sound card as the modem: AFSK 1200, G3RUH 9600, FX.25, IL2P, Robust Packet; PTT over RTS/DTR, CM108 or CI-V |
| [6PACK](https://paxon.app/hb/en/sixpack), [KISS serial](https://paxon.app/hb/en/kiss) | TNCs on a serial port, several ports or a ring as well |
| [Hostmode](https://paxon.app/hb/en/hostmode) | TNCs with TheFirmware and other WA8DED-compatible ones |
| [SCS PACTOR/PR](https://paxon.app/hb/en/pactor) | the PACTOR modems by SCS (DR-9400, DR-7x00, PTC-II), PACTOR and packet, serial or on the network (the DR modems not yet tried) |
| [AXUDP](https://paxon.app/hb/en/axudp), [AXIP](https://paxon.app/hb/en/axip) | AX.25 over the Internet or HAMNET, without a TNC |
| [AXUDP user access](https://paxon.app/hb/en/axudp-users) | Users of the own digipeater from any address, without entering them |
| [AATiS modems](https://paxon.app/hb/en/aatis) | AS296 and AS607 on the USB, without a driver |
| [PR430](https://paxon.app/hb/en/pr430) | the 70 cm transceiver, and the Quansheng UV-K5 V3 with 6PACK firmware |
| [TNC7multi](https://paxon.app/hb/en/tnc7multi) | in its position for FlexNet, its modem set by Paxon |
| [KISS over TCP](https://paxon.app/hb/en/direwolf) | Dire Wolf and other programs, TNCs on a network adapter |
| [AGWPE](https://paxon.app/hb/en/agwpe) | the AGW Packet Engine and programs with its interface (not yet tried with a real server) |
| [SRP](https://paxon.app/hb/en/srp), [IPKISS](https://paxon.app/hb/en/ipkiss) | TNCs in a ring with TRKISS, a TNC4e on the network |
| [PC/FlexNet](https://paxon.app/hb/en/flexnet) | via `flxapi32.dll` (Windows only) |

[AX.25](https://paxon.app/hb/en/ax25) layer 2 runs in Paxon NT, but for hostmode and FlexNet: with the
behaviour of TheFirmware 2.7b, plus AX.25 2.2 (modulo 128, XID, SREJ received).

**[PaxNet](https://paxon.app/hb/en/paxnet-overview)**

* A node (digipeater) with a prompt, stations heard, beacons and a sysop's login, across all radio
  channels, on hostmode TNCs and PC/FlexNet as [access only](https://paxon.app/hb/en/paxnet-ports#access)
* [Links](https://paxon.app/hb/en/paxnet-neighbours) to other nodes with FlexNet and NET/ROM (INP3),
  tried with (X)NET, LinBPQ and FlexNet32; DAMA master
* [Convers](https://paxon.app/hb/en/convers) with the protocol of ppconvers, with partners over radio or TCP
* A local [mailbox](https://paxon.app/hb/en/paxnet-mailbox), used as DieBox is
* [Without a desktop](https://paxon.app/hb/en/paxnet-headless), on a Raspberry Pi for example:
  [PAXNET.md](PAXNET.md) leads from the package to the running node

**User interface**

* German, English, French, Spanish, Italian, Portuguese and Dutch
* [Colours, fonts, sounds and notifications](https://paxon.app/hb/en/look-sound) of the system
* The window also works with a [Paxon on another computer](https://paxon.app/hb/en/remote-overview), in
  the local network or through a relay
* [Backup](https://paxon.app/hb/en/backup) of settings and data in one file

## New versions and privacy

Paxon NT sends nothing anywhere except over the radio ports and to the computers you set up, with one
exception that you choose: the check for new versions. Only if you agree does it ask GitHub by itself for
the latest release, at every start and every hour; GitHub sees your IP address and the program's version. A new version is
downloaded only when you agree to it, and installed only if its checksum matches. What is sent and how
each package is updated is described under [Updates](https://paxon.app/hb/en/updates) in the manual.
The menu item Info › Manual and F1 in a dialog open a page of the manual in the browser.

---

## Runtime requirements

* Windows 10/11 (x64), Windows 7 SP1 or later (32-bit build), macOS 11 or later, or Linux with X11 or
  Wayland
* Linux: ALSA for sound; file dialogs through xdg-desktop-portal or zenity; `pkexec` (polkit) to
  install new versions of the .deb, .rpm and Arch packages from the window
* A device: a sound card with a radio interface, a TNC, one of the modems above or an AXUDP partner
  ([which one](https://paxon.app/hb/en/choose-device))
* For [AXIP](https://paxon.app/hb/en/axip) the right to open raw sockets
* For [PGP](https://paxon.app/hb/en/pgp): GnuPG 2

FlexNet and GnuPG are separate programs by their respective authors. They are not part of this
repository.

Settings and data are files in the user's folder, not in the registry; an installed Delphi version stays
as it is, and its settings are [taken over](https://paxon.app/hb/en/from-paxon3) at the first start. The
files, folders and options of the command line are in the manual's
[reference](https://paxon.app/hb/en/reference), and `paxon-core --help` and `man paxon-core` list those of
the core.

### Window and core

Every package carries two programs: the window `paxon` and the core `paxon-core` (ports,
connections, transfers; no windows). The window starts the core beside it and talks to it over
a WebSocket on this computer; it does not run without `paxon-core`. The core can also run on its own:

* [Without a window](https://paxon.app/hb/en/without-window), as a service of the user or the computer
  (Windows service, systemd, LaunchAgent)
* For windows on other computers, in the [local network](https://paxon.app/hb/en/lan) or behind NAT
  [through a relay](https://paxon.app/hb/en/relay)
* For the [window in a desktop browser](https://paxon.app/hb/en/browser), with nothing installed, through a relay
* On a [server or Raspberry Pi](https://paxon.app/hb/en/server) without a desktop: the package
  `paxon-core` alone, set up on the command line

### Relay (self-hosting)

`paxon-relay` lets a window reach a core behind NAT: both connect outward to the relay, which
passes their end-to-end encrypted bytes through and keeps nothing. It has its own version and
releases (tags `relay-v<version>`), with archives for Linux on x86_64 and aarch64, and is not part of the
program's packages. The manual ([Own relay](https://paxon.app/hb/en/own-relay)) and
[packaging/relay/README.md](packaging/relay/README.md) describe the installation behind a reverse proxy
with TLS.

---

## Layout

| Crate | Content |
|---|---|
| `crates/paxon` | The window `paxon`: windows, dialogs (`src/forms`, one module per form) and their logic |
| `crates/paxon-core` | The core `paxon-core`: the server for windows and apps, its relay link, notifications, the command line |
| `crates/paxon-engine` | The core in a process: devices, extensions (transfers, remote commands, PGP), its settings |
| `crates/paxon-link` | Between window and core: connections, the local core found or started, keys, access lines, the way through a relay |
| `crates/paxon-system` | Services, the end of the session, updates with administrator rights |
| `crates/paxon-backup` | Backup, restore and the diagnosis package, ZIP files |
| `crates/paxon-base` | Version, log, file names, the starters of the shared library |
| `crates/paxon-shared` | `paxon_nt.dll` / `libpaxon_nt.dylib` of the Windows and macOS packages: window and core once, loaded by small starters |
| `crates/paxon-web` | The window for desktop browsers (WebAssembly); the page around it is `packaging/web` |
| `crates/paxon-dev` | Developer tool (renders of the forms, self tests); not shipped |
| `crates/proto` | Protocol between core and windows: Noise-encrypted WebSocket messages (also for WebAssembly) |
| `crates/proto-ts` | The TypeScript types of the protocols, generated from the Rust source (for the app Paxon Remote); not shipped |
| `crates/paxon-relay` | The relay server (own version and releases) |
| `crates/widgets` | Own widget layer: framebuffer, drawing, fonts, windows, Windows 11 look |
| `crates/paxcore` | Channels, connections and their text streams, the journal of the consoles |
| `crates/ax25` | AX.25 layer 2 (pure logic, no clock or I/O) |
| `crates/convers` | The convers of PaxNet: users, channels and the protocol between servers (pure logic, no I/O) |
| `crates/mailbox` | The mailbox of PaxNet: its commands, messages and boards (pure logic, no I/O) |
| `crates/node` | PaxNet, the node: connects through it, its prompt, beacons, FlexNet and NET/ROM (pure logic, no I/O) |
| `crates/devices` | AXUDP, AXIP, KISS, 6PACK, SRP and IPKISS TNCs, AATiS USB modems, TNC7multi, PR430, Direwolf, AGWPE, soundmodem, hostmode, FlexNet |
| `crates/soundmodem` | AFSK and G3RUH modulator and demodulator with HDLC, FX.25 and IL2P, Robust Packet (pure logic, no I/O) |
| `crates/soundcard` | The sound card for the soundmodem: recording and playing |
| `crates/flexnet-api` | PC/FlexNet kernel interface and the pipe protocol of the helper |
| `crates/flexnet-helper` | `paxon-flexnet`: 32-bit helper that loads `flxapi32.dll` |
| `crates/transfer` | AutoBIN, DIDADIT, YAPP, 7Plus, GoText, text transfer, BinSplit |
| `crates/services` | Remote commands, sounds, notifications, sound card access, PGP |
| `crates/stationdb` | Station database |
| `crates/config` | Settings files and the import of the Delphi settings |
| `crates/cp1252` | Windows-1252 (the Delphi version's files, stations sending Latin-1) |
| `crates/delphi` | Formats of the Delphi version that several crates read or write |
| `crates/paxtypes` | Types that the settings, the station database, the services and the core share |
| `crates/pxtext` | Text as Paxon sends it: control characters, line wrapping, its prompt |
| `crates/locale` | The user's formats of date, time and numbers |
| `crates/tempname` | New files with unique names, temporary files |
| `crates/portable` | Time, files and threads for the window, in a browser as well |
| `crates/update` | The check for new versions on GitHub, their download and installation |
| `crates/i18n` | The texts in German, English, French, Spanish, Italian, Portuguese and Dutch (`texts/de.toml`, `en.toml`, `fr.toml`, `es.toml`, `it.toml`, `pt.toml`, `nl.toml`) |

The manual is in `handbook/`: a Markdown file per page in the seven languages of the program,
`toc.json` with their order and addresses, and the drawings. German and English are written together,
the others translated from the German page (`translated.txt`: from which state). paxon.app shows it; its pictures of windows are drawn by the
program itself. The rules for writing it are in [`handbook/README.md`](handbook/README.md).

The console font `Paxon.fon`, the images and the icons are in `resources/` and built into the
program by `crates/paxon/build.rs`.

A form is a module of `crates/paxon/src/forms` whose `build` lays out the controls with the
texts of a language; the texts are keys of the catalogs (`[form.<module>]`). German is the
original: `de.toml` has every text, the other catalogs only translate them, and what they
miss is shown in German. Texts with arguments have `{}` placeholders (`{0}` for the first
argument, `{:02}` for two digits; `crates/i18n/src/format.rs`).

Dialogs and menus are drawn in Segoe UI 9 (`widgets::font::DIALOG_FONT`): the system's
(Windows), else the built-in Selawik, Microsoft's free font with the metrics of Segoe UI.
Characters Selawik lacks come from Paxon Modern. The tests measure every text in Selawik and,
where the system has it, in Segoe UI. `PAXON_FONTS` names a font directory searched first;
`PAXON_FONTS_ONLY=1` leaves out the system's fonts (CI renders with the built-in ones only).

The product version is set only in the root `Cargo.toml` (`version` of `[workspace.package]`,
MAJOR.MINOR.BUILD, now 4.0.4072); `crates/paxon-base/src/version.rs` and the packaging scripts
(`packaging/version.sh`, `version.ps1`) read it from there. A version bump also changes
`Cargo.lock` (`cargo metadata` or any build without `--locked` writes it).

## Build

```
cargo build
cargo test
cargo run -p paxon-dev -- --render settings --page 0 --out out/settings.png --show
cargo run -p paxon-dev -- --render-all out/all --lang EN
cargo run -p paxon-dev --release -- --handbook out/handbook
```

The developer modes are the separate program `paxon-dev` (`crates/paxon-dev`), which the
packages do not ship; `paxon` itself knows only `--config`, `--lang`, `--import-registry`,
`--import-reg` and `--version`. `--render` draws a form as it appears when opened (for the
settings dialog with the page `--page` filled in), `--show` opens it in a window; the renders
are the visual check of a form. `--handbook` draws the pictures of the manual. Paxon NT, not
the Delphi version, is the measure for its forms. `crates/paxon/tests/texts.rs` checks in every
language that the texts fit their controls and that the access keys are unique, `spacing.rs`
the room between the controls and that they stand on common lines, `handbook.rs` the pages of
the manual (with `--features scenes`). Before a commit: `cargo fmt --all` and `cargo clippy
--workspace --all-targets --locked --features services/audio -- -D warnings` (the CI checks
both).

### FlexNet helper (Windows)

PC/FlexNet's `flxapi32.dll` is a 32-bit DLL, which the 64-bit `paxon.exe` cannot load. Paxon NT
starts the helper `paxon-flexnet.exe` (crate `crates/flexnet-helper`) and forwards the kernel
calls through its stdin/stdout. The DLL creates its shared memory in the `Global\` namespace,
which needs administrator rights; when Paxon NT runs without them, it starts the helper once more
with them (one UAC prompt per start of the device) and talks to it over two named pipes, while
Paxon NT itself keeps running without them. Build it for i686 and put it next to `paxon.exe`:

```
rustup target add i686-pc-windows-msvc
cargo build -p flexnet-helper --target i686-pc-windows-msvc --release
copy target\i686-pc-windows-msvc\release\paxon-flexnet.exe target\debug\
```

In debug builds the environment variable `PAXON_FLEXNET_HELPER` names a helper elsewhere (a
release build always uses the one beside the program). The plain `cargo build` also builds the
helper for the host (64-bit): enough for the tests (`paxon-flexnet --fake` serves an in-memory
kernel), but it cannot load the DLL. Setting `PAXON_FLEXNET_TEST_HELPER` to the i686 helper runs
`cargo test -p flexnet-helper` against it.

## Building packages

Scripts in `packaging/` (one directory per system), output in `out/` (staged files in
`out/stage`). `<version>` and `<release>` are the release version VERSION.BUILD from
the root `Cargo.toml` (4.0.4072); only the Windows programs carry the four-part file
version (4.0.0.4072).

| System | Command | Result |
|---|---|---|
| Windows | `pwsh packaging/windows/build.ps1` | `Paxon-<version>-windows-x64-setup.exe` (NSIS, `paxon.nsi`) and `Paxon-<version>-windows-x64.zip` |
| Windows 7 | `pwsh packaging/windows/win7.ps1` | `Paxon-<version>-windows7-x86-setup.exe` (`paxon.nsi` with `X86`, to `Program Files\Paxon NT`) and `Paxon-<version>-windows7-x86.zip`: built for i686 with YY-Thunks and VC-LTL5 (downloaded at pinned versions), for Windows 7 SP1 and later |
| Linux | `packaging/linux/build.sh [--no-audio] [--no-deb] [--appimage] [--arch] [--rpm] [--target i686-unknown-linux-gnu\|armv7-unknown-linux-gnueabihf]` | `Paxon-<version>-linux-<arch>.tar.gz`, `paxon_<version>_<arch>.deb` and `paxon-core_<version>_<arch>.deb`, optional AppImage, Arch packages `paxon-<release>-1-<arch>.pkg.tar.zst` and `paxon-core-<release>-1-<arch>.pkg.tar.zst` and rpms `paxon-<release>-1.<arch>.rpm` and `paxon-core-<release>-1.<arch>.rpm`; `<arch>` is that of the machine, `x86_64`, `aarch64`, `i686` or `armv7` (`amd64`, `arm64`, `i386` or `armhf` for the .deb); `--target` cross-builds the i686 or armv7 tar.gz and .debs on x86_64 (armv7 with `arm-linux-gnueabihf-gcc`, `packaging/linux/armhf-tools.sh` sets up Ubuntu for it, for the ALSA library with 64-bit `time_t` of Debian 13 on, `third_party/alsa`; i686 and armv7 have no AppImage, Arch package or rpm) |
| Arch Linux (AUR) | `packaging/arch/PKGBUILD` with `makepkg` | builds the release's source as the split package `paxon` and `paxon-core`; `packaging/arch/build.sh` tries it in an Arch container |
| macOS | `packaging/macos/build.sh [--universal] [--dmg]` | `Paxon-<version>-macos-<arch>.zip` with `Paxon.app`, optional `.dmg` |
| Relay | `packaging/relay/build.sh` (Linux) | `paxon-relay-<relay version>-linux-<arch>.tar.gz` with `paxon-relay`, its systemd unit, `relay.toml` and `README.md` |

The scripts build with the profile `dist` (release with fat LTO and one codegen unit, about 1 MB
smaller per program; `target/dist`, `target/<target>/dist`); `--no-build` (Windows `-NoBuild`)
packages what is already there.

**Windows** needs NSIS 3 (`makensis` in PATH or in `Program Files (x86)\NSIS`) and the Rust
target `i686-pc-windows-msvc` for the FlexNet helper. The installer offers German, English,
French, Spanish, Italian, Portuguese and Dutch, the MIT license per language, start-menu folder, desktop icon, file types (`.pxd`,
`.pxf`, `.pxi`, `.pxs` with the document icon), uninstaller with "keep settings" or "uninstall
completely". It installs the 64-bit program to `Program Files\Paxon` with its own uninstall
entry in the 64-bit registry view, so an installed Delphi version (`Program Files (x86)\Paxon`)
stays. Contents: `paxon.exe`, `paxon-core.exe`, `paxon_nt.dll`, `paxon-flexnet.exe`, `README.txt`,
`LICENSE.md`, `IBMPlexMono-LICENSE.txt`, `Selawik-LICENSE.txt`. `paxon.exe` and `paxon-core.exe`
are small starters (features `paxon/shared`, `paxon-core/shared`) of `paxon_nt.dll` (crate
`paxon-shared`), which holds the window and the core once, with the forms, fonts and sounds,
and runs in their process. `7z l out\Paxon-<version>-windows-x64-setup.exe`
lists them. The option to set up the core as a service and its firewall rule are described in the
[manual](https://paxon.app/hb/en/server#other-systems). A running window or core ends by itself for
the installation, its settings and links kept (`paxon-core --close-running`); afterwards a core that ran without a
window runs again, and a window with the last page of the setup ("Run Paxon" is ticked then).

**Linux** needs `libasound2-dev` for sound (`--no-audio` builds a silent program), `dpkg-deb`
for the .deb (`dpkg-shlibdeps` from `dpkg-dev` fills in library versions); `cargo build`
downloads nothing. Two packages are made from one build, from the trees in
`out/stage/linux/pkg`: `paxon-core` installs `/usr/bin/paxon-core`, the systemd units
(`packaging/linux/paxon-core.service`, `paxon-core.user.service`), `sysusers.d`, `tmpfiles.d`
and the udev rule, and depends on glibc, libgcc and libasound only; its scripts
(`paxon-core.postinst`, `paxon-core.prerm`) restart a running service on an update and stop it
on removal. `paxon` installs `/usr/bin/paxon`, the `.desktop` file and the hicolor icons, and
depends on `paxon-core` of the same version or a newer one, libasound2 (with sound) and the X11
or Wayland libraries. `--arch` packs the same files with nfpm (`packaging/linux/nfpm.yaml`,
`nfpm-core.yaml`) as Arch packages, with the dependencies of `packaging/arch/PKGBUILD`, and
`--rpm` as rpms for Fedora and openSUSE, which require the libraries by soname. For a new release the PKGBUILD needs the new
`pkgver` and the checksum of the tag archive; `arch-pkgbuild.yml` sets both (see below).

The AppStream metadata (`packaging/linux/app.paxon.Paxon.metainfo.xml`, app ID
`app.paxon.Paxon`) lists the releases; the release workflow checks that its newest `<release>`
is VERSION.BUILD. The AppImage carries it, and the
[AppImage catalog](https://appimage.github.io) takes the description and the screenshot from it.

**macOS**: bundle ID `app.paxon.Paxon`, icon made with `iconutil`; the window
`Contents/MacOS/paxon` and the core `Contents/MacOS/paxon-core` are starters of
`Contents/Frameworks/libpaxon_nt.dylib`, as on Windows; the core's LaunchAgent `Contents/Library/LaunchAgents/app.paxon.core.plist`. The dmg is made with
[dmgbuild](https://github.com/dmgbuild/dmgbuild) (`python3 -m pip install dmgbuild`, macOS 14 or
later; the release workflow pins it in `packaging/macos/dmgbuild-requirements.txt`): a window with
Paxon and a link to Applications on a background with an arrow (`dmg-settings.py`; the background
is drawn by `dmg-background.py`, which needs Pillow).

**Signing** is prepared, not done without credentials: Windows signs `paxon.exe`,
`paxon-core.exe`, `paxon_nt.dll`, `paxon-flexnet.exe`, the uninstaller and the setup when `SIGN_THUMBPRINT` names a certificate in
`CurrentUser\My` (`packaging/windows/sign.ps1`; `SIGN_TIMESTAMP`, `SIGNTOOL` optional). macOS
signs with `MACOS_SIGN_IDENTITY` and notarizes with the notarytool keychain profile
`MACOS_NOTARY_PROFILE` or an App Store Connect API key (`APPLE_API_KEY_FILE`,
`APPLE_API_KEY_ID`, `APPLE_API_ISSUER`).

## CI and releases

`.github/workflows/ci.yml` checks every push: `cargo fmt --check` (`rustfmt.toml`), `cargo deny
check` (`deny.toml`), Clippy with `-D warnings` and the tests on Windows, Linux (x64, arm64 and
i686, the latter cross-built on x64; armv7 cross-built and checked by Clippy only) and macOS,
that all forms render bit-identically on the five, that the protocol builds for WebAssembly,
and it draws the pictures of the manual, sets the core up as a service (Windows and Linux
system service, macOS LaunchAgent) and talks to it.

`.github/workflows/release.yml` builds the packages with the scripts above: Windows installer
and zip (x64, and Windows 7 x86), macOS universal dmg, Linux tar.gz and AppImage and the .deb,
.rpm and Arch packages of `paxon` and `paxon-core` for x86_64 and aarch64 (each on a runner of
its architecture), tar.gz and the .debs for i686 (cross-built on x64 Ubuntu 22.04) and armv7
(cross-built on x64 Ubuntu 24.04, run under qemu for the checks): 27 files and
`SHA256SUMS.txt`. The relay is released apart by `.github/workflows/relay.yml` (tags
`relay-v<version>`).
`.github/workflows/arch.yml` builds the PKGBUILD from the checkout in an Arch container when the
packaging or the dependencies change. Pushing a tag `vVERSION.BUILD`
(the version in `Cargo.toml`, now `v4.0.4072`) waits for the CI run of the same commit on `main`
(without one it runs the checks itself), signs (Certum
SimplySign on Windows, Developer ID and notarization on macOS) and creates a draft release with
the packages, `SHA256SUMS.txt` (every file listed in it attested with its build provenance,
`gh attestation verify <file> --repo udvlp/Paxon-NT`) and the notes from
`packaging/release-notes.md`, headed by
"What's new" from `packaging/whats-new/VERSION.BUILD.md` (a tag without that file fails). The secrets are
in the environment `release` (see the comments in the workflow); a tag without them fails. Run
by hand, the workflow only builds the packages as artifacts, unsigned (on macOS signed ad hoc)
where the secrets are missing.
`.github/workflows/homebrew.yml` moves the cask `Casks/paxon.rb` in
[udvlp/homebrew-tap](https://github.com/udvlp/homebrew-tap) to each published release (version
and SHA-256 of the dmg), with the token `HOMEBREW_TAP_TOKEN` of the environment `homebrew`.
`.github/workflows/arch-pkgbuild.yml` moves `packaging/arch/PKGBUILD` and `.SRCINFO` on `main`
to each published release (`pkgver`, `pkgrel` 1 and the SHA-256 of the tag archive) and
commits them as "Arch: PKGBUILD for VERSION.BUILD".

---

## License

Paxon NT is licensed under the **MIT License**, see [LICENSE.md](LICENSE.md).

The built-in console font Paxon Modern (the "modern font") is IBM Plex Mono Medium (© 2017 IBM
Corp.) with the alternate g, ß, # and l of its stylistic sets as the usual glyphs, renamed
because the license reserves the name "Plex"; the same file as Delphi Paxon's, made there by
`Tools/MakeModernTtf.py`. It is licensed under the SIL Open Font License 1.1, see
[resources/fonts/IBMPlexMono-LICENSE.txt](resources/fonts/IBMPlexMono-LICENSE.txt); the packages carry it as
`IBMPlexMono-LICENSE.txt`.

The built-in dialog font Selawik (© 2015 Microsoft Corporation, with Reserved Font Name
Selawik), Microsoft's free stand-in for Segoe UI with its metrics, draws dialogs and menus where
the system has no Segoe UI (macOS, Linux). It is licensed under the SIL Open Font License 1.1,
see [resources/fonts/Selawik-LICENSE.txt](resources/fonts/Selawik-LICENSE.txt); the packages
carry it as `Selawik-LICENSE.txt`.

The FlexNet interface follows the C headers of FlexNet (DK7WJ). The AX.25 layer reproduces the
layer 2 behavior of TheFirmware 2.7b (NORD><LINK) without taking over its code.

## Author

Copyright 1996–2026 Ulf Haueisen, DG1FAZ, <ulf@paxon.app>
