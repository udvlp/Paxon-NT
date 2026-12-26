# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Paxon NT is a Rust reimplementation of Paxon, a packet radio terminal written in Delphi 7
(source at `D:\Paxon\src`, version 3.20, build 3046, on this machine). It keeps Paxon's look
(as on Windows 11), features, settings and files on Windows, macOS and Linux. The Delphi version is
legacy: changes are made in Paxon NT, and Paxon NT itself is the measure, not the Delphi original
or its screenshots. The README
covers runtime requirements, packaging and releases in detail; read it before touching
`packaging/` or `.github/workflows/`.

## Commands

CI (`.github/workflows/ci.yml`) runs fmt, deny, then on Windows, Linux (x64, arm64, i686
cross-built on x64 with `CARGO_BUILD_TARGET`) and macOS (armv7, cross-built the same way, runs
Clippy only: no tests, no renders):
`cargo clippy --workspace --all-targets --locked --features services/audio -- -D warnings` and
`cargo test --workspace --release --locked --features services/audio`; on Linux also
`cargo doc --workspace --no-deps --locked --features services/audio` with
`RUSTDOCFLAGS="-D warnings"` (no broken or private links in doc comments). The job `service` sets
the core up as a service (Windows and Linux system service, macOS LaunchAgent) and runs the
ignored test `the_service_core_answers` of `crates/paxon-core/tests/link.rs` against it. Format
and Clippy must be clean before a commit.

Rendering forms (the visual check: look at the renders) with the developer tool `paxon-dev`
(`crates/paxon-dev`, not shipped; also `--selftest-axudp`, `--advances`, `--pixels`, `--zoom`,
`--dump-proto` for a recording of protocol messages in hex):

```
cargo run -p paxon-dev -- --render settings --page 0 --out out/settings.png --show
cargo run -p paxon-dev -- --render-all out/all --lang EN
cargo run -p paxon-dev -- --render-all out/all200 --scale 2
cargo run -p paxon-dev -- --run <form>           # one form interactive
cargo run -p paxon-dev -- --advances "Text" --scale 2 --smoothing system --out out/text.png
```

`<form>` is a module name of `crates/paxon/src/forms`. Forms may move away from the Delphi
original when Paxon NT is better for it. Text fit and access keys are checked by
`crates/paxon/tests/texts.rs`, for every language, at 100 to 400 %, in Selawik and (where the system has it)
Segoe UI; the room between controls and frames (below a label's 16 px line, between and beside
controls, the margins of windows, pages and group boxes) by `crates/paxon/tests/spacing.rs`,
the same way. `PAXON_BLESS=1` rewrites the form
tree snapshot (`crates/paxon/tests/form_trees.txt`), the hashes of the forms drawn with the
built-in fonts (`crates/paxon/tests/renders.txt`, DE/EN at 100 and 200 %), the AX.25 golden frames
(`crates/ax25/tests/golden_frames.txt`), the transfer action sequences
(`crates/transfer/tests/action_sequences.txt`) and the bytes of the protocol between client and
core (`crates/proto/tests/golden.txt`, `crates/paxcore/tests/golden_messages.txt`; a recorded
line that no longer reads needs a new `proto::VERSION`), of the relay's protocol
(`crates/paxon-relay/tests/golden.txt`, `paxon_relay::protocol::VERSION`), the service files of
the packages (systemd units, `sysusers.d`, `tmpfiles.d`, the LaunchAgent plist;
`paxon_system::service`) and the TypeScript of both protocols (`crates/proto-ts/ts/`: a change to
a message, or to a type it carries, needs `PAXON_BLESS=1 cargo test -p proto-ts --test
generated`). CI also renders all forms (with `paxon-dev`)
on all five systems with the built-in fonts only (`PAXON_FONTS_ONLY=1`) and requires
bit-identical images, so rendering must stay deterministic and platform-independent. The
program smooths TrueType text as the system does (`widgets::smoothing`: ClearType-like subpixel
with the system's contrast on Windows, the desktop's setting on Linux, grey on macOS);
`paxon-dev` and the tests smooth in grey unless `--smoothing rgb|bgr|mono|system` is given.
Under subpixel smoothing TrueType is hinted for ClearType, otherwise for bilevel rendering;
text drawn at a display scale keeps the scaled font's rounded advances, as Windows draws it.

Dialogs and menus use Segoe UI 9 (`widgets::font::DIALOG_FONT`, `Fonts::dialog`); the layout
and the font-dependent tests take Selawik where there is no Segoe UI (`Fonts::with_selawik`).
`PAXON_FONTS` names a font directory searched first.

## Architecture

Workspace of crates under `crates/`; dependencies point down this list roughly:

- `paxon` – the binary and a library. `src/window.rs` runs the program (`--config`, `--lang`,
  `--import-registry`, `--import-reg`, `--version`), `src/main.rs` only calls it. `src/app/`
  is the running program (main window, channels, dialogs, core events); both are in the
  library for `paxon-shared`.
- `paxon-dev` – the developer tool (`--render`, `--render-all`, `--run`, `--selftest-axudp`,
  ...) on top of the `paxon` library (`form_set`, `resources`);
  never packaged. `src/forms/` has one module per window/dialog/settings page; the
  library part (`src/lib.rs`) holds everything testable without windows.
- The core's side without windows (no widgets/winit) is six crates in layers; what several need
  lies below them, and nothing points up. The window uses the first five (re-exported by `paxon`
  under short paths: `paxon::setup`, `paxon::link`, ...), never `paxon-core` (`deny.toml` checks
  it): it reaches the server over the protocol only.
- `paxon-base` – what every program needs: `version`, `log`, `paths` (file names, the folder and
  accounts of the system service, `sibling`), `private` (files with keys, readable by the user
  only), `quiet` (programs run without a console window), `shared` (the starters of the shared
  library, feature `shared`).
- `paxon-engine` – the core in a process, from the settings to the running `CoreLink`: `state`
  (what the extensions share: `Shared`, `ExtSettings`, the folders, the texts' variables),
  `ext` (`AppExtensions`, the hooks of `paxcore`) on top of `remote`, `transfers`, `pgpcheck`,
  `sendfile`; `specs` (a device of the settings as `DeviceSpec` or `LinkSpec`), `ports` (the
  `DeviceFactory`), `setup` (the core settings from the configuration), `core_link`, `host`
  (settings → core and ports, links kept at the end), `check` (the settings looked over for
  `paxon-core --check` and the log: unknown keys, `config::unknown_keys`; lines of PaxNet nobody
  can read, `paxcore::node_lines`; ports with their numbers and names).
- `paxon-system` – what has to do with the operating system: `service`
  (`--install-service`/`--uninstall-service`/`--service-status` `--system|--user`, run with
  `--service`: Windows service `PaxonCore` or a logon task, systemd units with `sd_notify`,
  launchd, a file each in `service/`; the unit and plist files in `packaging/` are its generated
  texts), `takeover` (the data a system service takes over), `session` (also the window's) ends
  the core cleanly on signals and the end of the session, `elevate`, `running`
  (`--close-running`, `--start-again`: the Windows setup ends the windows and cores of its folder
  as the end of the session does and starts them again as the user); `upgrade` the core updated
  on a client's request (`proto::upgrade`, fixed like the brake): the packages' helper
  (`--apply-update`, root through `paxon-core-update.path`, Windows service `PaxonCoreUpdate`)
  downloads and installs the release, AppImage and macOS app replace themselves
  (`update::replace`) and end with `RESTART_CODE` as a service, else start the new program
  (`start_again`); without a service a window of the core's computer that knows
  `Event::UpdateProgram` updates itself and its core instead (`app/updates.rs`); a core's
  reasons are the fixed texts of `proto::upgrade::Reason`, worded by the window.
- `paxon-link` – what lies between a window and a core: `link` is the window's side (`remote`:
  `RemoteLink`, a `CoreLink` over a WebSocket or through a relay; `local`: `connect_local`,
  which finds or starts the local core; `choice`: `CoreChoice`, `Favorites`); the window always
  runs on it (`main.rs` `separate_core`) and does not start without `paxon-core` next to it.
  `transport` the connections of both sides (a WebSocket over TCP, or a pumped one: relay,
  `wss://`) and their times; `messages` reads and writes the `Command`s and `Event`s for both
  sides (not generic: serde's code for a type is made anew in every crate that asks for it, and
  the linker keeps each copy, so no other crate of the program decodes them itself);
  `relay::client` a client's way through a relay, `relay::key` the
  core's key pair (`<stem>-relay.key`); `clients` (`<stem>-clients.toml`,
  `--add-client`/`--remove-client`/`--clients`), `access` the access line
  `paxon://connect?...` and its QR code; `lock` (`<stem>-core.lock` next to the settings:
  address and local key, held with a shared file lock), `folder` (`paxon-folder.lock`: one core
  per data folder), `failed` (why a core did not start), `aside` and `packages` (a window of the
  Linux packages has its own installed with `pkexec paxon-core --install-update VERSION`, which
  also renews the core that runs on).
- `paxon-backup` – `backup`: File › Backup and `--backup`/`--restore`/`--diagnosis` (a ZIP file,
  `archive`; a new file with a password or key must be taken out or left out there; what is put
  back waits as `<stem>-restore.zip` for the window's next start, `apply_staged`).
- `paxon-core` – the server and the program `paxon-core` (`cli`; its `main.rs` only calls it):
  `server` (WebSocket clients over `proto`, a reader and a writer thread each, `server/listen.rs`;
  one loop, `server/hub.rs`, `Hub`: a method per message, answers only to the asker, console
  output per client subscription; `server/settings.rs`: the settings file the clients change),
  `network` (the listener for other computers at `general.listen`, besides the loopback one of the
  lock file: changed while the core runs, tried again while it fails), `relay::core` the core's
  link to a relay (`general.relay`, each session handed to the server as a
  `transport::Transport`, `ServerHandle::adopt`); `push` the notifications for the app while no
  client with its key is connected (`Command::SetPush`, kept in `<stem>-push.toml`; encrypted
  with a key derived from the client's, handed to the relay as `ToRelay::Notify`; Paxon Remote
  decrypts and words them natively); `dialect` and `hidden` (below, `paxcore`); `files` the
  uploads, folder lists and downloads a client on another computer asks for (`<stem>-uploads`,
  emptied at every start). `server/port_log.rs` logs the states of the ports, changes only;
  `--check` (`cli/check.rs`) and `--system` for the commands about data are for a core without a
  window, whose guide is `PAXNET.md`/`PAXNET.de.md` with `packaging/examples` (in the packages
  too; `tests/guide.rs` checks the examples and that the tables have every key of the devices).
  A system service whose settings cannot be read ends (`service::UNUSABLE_SETTINGS`); systemd
  tries again until the file is mended.
  Options `--config`, `--listen`, `--foreground`, `--with-clients`
  (started by the window: ends after its last client unless `general.core_keep_running` or PaxNet
  runs); its log is `paxon-core.log`. Every package ships `paxon-core` beside `paxon`, on Linux
  .deb/.rpm/Arch as a package `paxon-core` of its own that `paxon` needs in the same version,
  `packaging/linux/build.sh`. `tests/processes.rs` and `tests/link.rs` run cores as processes over
  AXUDP with clients over WebSockets.
- `paxon-shared` – the shared library `paxon_nt` (cdylib: `paxon_nt.dll`, `libpaxon_nt.dylib`)
  of the Windows and macOS packages: the window and the core once. There `paxon` and
  `paxon-core` are built with the feature `shared` (`paxon/shared`, `paxon-core/shared`) as
  small starters that load it beside them (`paxon_base::shared`, on macOS from
  `Contents/Frameworks`) and run its entry `paxon_run_window` or `paxon_run_core` in their own
  process, so the program's path, the service and the firewall rule stay theirs. Linux and the
  tests use the two full programs.
- `widgets` – own widget layer. Everything is drawn in software into a CPU framebuffer
  (tiny-skia, skrifa, softbuffer, winit); only the window frame is native. `Control` is a tree
  of controls with a `Kind` enum (`widget.rs`); `interact/` does focus, tab order, hit testing
  and input dispatch; `window/` is the winit event loop and hosting of forms.
  winit's macOS part `winit-appkit` is a patched copy in `third_party/winit-appkit`
  (`[patch.crates-io]`, outside the workspace, not formatted): an event a nested run loop
  (rfd's modal file panel, a drag session) wants to hand over while a handler runs waits until
  it returns, instead of panicking (winit#3992). It goes once winit does that itself.
- `paxcore` – Paxon without UI: ports, connections, channels, text streams. Runs in its own
  thread (`CoreHandle::spawn`); the UI sends `Command`s and receives `Event`s, a waker
  (winit `EventLoopProxy`) wakes the event loop. Two port kinds: frame ports (AXUDP, AXIP, IPKISS,
  KISS, 6PACK, SRP, AGWPE; layer 2 is the `ax25` engine inside the core) and link ports (hostmode TNCs,
  FlexNet; layer 2 in the device), besides them the port of the node (below). `Command::AddPort` names the device as the settings describe it
  (`config::DeviceKind`); the core has it built by a `DeviceFactory` (`paxon_engine::ports::Devices`,
  in tests `TestDevices`). Transfers, remote commands, passwords and the station database
  plug in through the `Extensions` trait, implemented in `paxon-engine/src/ext.rs` (runs in the core
  thread; its state is in `Shared`, which the window thread never touches). `paxcore` has no
  `i18n`: the texts it writes itself (`paxcore::Say`: connect lines, APRS, messages) are worded
  by `Extensions::say` in the core's language (`paxon-engine/src/ext/words.rs`; German without
  it); states and errors go to the window as types, which words them (`paxon::status_text`).
  `paxon-core` starts the core through `paxon_engine::core_link` (`CoreParts`, `in_process`); the window talks to it only
  through the `CoreLink` trait (`RemoteLink`; `app/fake_core.rs` in the tests). `Command` and
  `Event` are serializable (serde, CBOR internally tagged with `t`, an `Unknown` variant for what a newer
  peer sends, struct variants only; `paxcore/tests/wire.rs`); commands with an answer carry a `RequestId`
  that the answer hands back. Only `Command` and `Event` have `Unknown`: a new variant of an
  enum inside them (`ConnStatus`, `OutputKind`, ...) needs a new
  `proto::VERSION` (domain types get no fallback variant). A new kind of device
  (`config::DeviceKind`) needs none: it is named in `paxcore::knows::DEVICES`, a window offers it
  only for a core whose Hello names it, and the core hides it from a window that does not know it
  and keeps it in the settings such a window gives back (`paxon_core::hidden`). The core serves the app in the
  version before its own as well (K-2, `paxon_core::dialect`): raising `proto::VERSION`
  freezes the old version's types in `dialect::prev` in the same change (steps in its doc
  comment; a test fails otherwise). A message that does not decode is
  logged and passed over on both sides, never a reason to disconnect. The window thread reads
  the station database from its own copy (`app/stations.rs`), filled by `Event::Stations`/`Event::Station` and changed through
  `Command::PutStation`/`DeleteStation`, and plays all sounds itself (hooks ask for theirs
  with `Event::Sound`). The text of the consoles belongs to the core: a journal of logical
  lines per channel (`paxcore::journal`, mapped files `Text Buffers\JournalNN.pxj`, taking
  over the older `.pxm` and the Delphi `.pxn`); the window asks for it with
  `Command::JournalPage` and wraps the lines into its consoles (`app/textbuffers.rs`).
- `node` – PaxNet, the node (digipeater) on the frame ports (it greets with that name, as
  FlexNet and (X)NET do with theirs), sans-I/O: `Input`s from the core, `Action`s back:
  connects through it across ports (two coupled links, the caller's UA after the far one's),
  the prompt with its commands, stations heard, beacons, blocked stations, the sysop's login
  (`sysop`) and changes of the settings at the prompt with FlexNet's commands (`remote`,
  `Action::Change`; `paxcore/src/core/node_remote.rs` makes them, what may shut the sysop out on
  trial until `OK` over a new connection, and has them written, `Extensions::devices_changed`),
  FIND. With other nodes: `flexnet` (link time, token, destinations, route queries, neighbours
  finding each other) and `netrom` (NODES, L3, L4 circuits, INP3), both sans-I/O of
  their own; `neighbours` runs them over one AX.25 link per neighbour (the PID tells them apart)
  and gives the circuits of NET/ROM out as links of the port `Port::NETROM`; `route` chooses the
  way. A Local under one of the node's own calls (`Config::station`, as FlexNet's `P S` and `L`)
  takes the connects to it, never told to neighbours; while it does not answer the node does. `net_tests.rs` runs nets of several nodes. Written from the descriptions in
  `docs/node/` only: never take code from other nodes. Its texts on the air are English and
  fixed. In the settings it is a kind of device (`DeviceKind::Node`, one per core,
  `device-node` in `knows::DEVICES`), so it has a port of its own, over which the operator
  connects (`paxcore/src/link/node.rs`, `NodeLayer`); the device page does not list it, Tools ›
  PaxNet sets it up (`app/node_dlg.rs`, `node_form.rs`). View › PaxNet Status shows its neighbours,
  destinations and visitors (`Command::NodeState`, `core/node_state.rs`; `forms/node_view.rs`).
  Its convers (`convers.rs`; the settings' `convers` names the partners, over AX.25 or, with
  `Action::Dial`, TCP: `paxcore/src/core/node_tcp.rs`) is the crate `convers`.
  `paxcore/src/core/node.rs` connects it to the frame ports: its links are no connections and
  take no channel; `AddPort` for the port it has already changes its settings in place. Its
  settings name a port by `PortInfo::node_id` (AXUDP devices on one UDP port share the radio
  ID). `core/transmitter.rs` lets ports on one transmitter take turns. A short restart keeps its
  connections: `Node` is serializable (`node/src/resume.rs`; a new field in its state is
  `#[serde(default)]`, the test `a_state_of_before` reads the recorded `net_tests/kept.txt`),
  `core/node_keep.rs` writes it at the end with the snapshots of its links (`Extensions::keep_node`:
  `<stem>-paxnet.state`, read once) and goes on with it at the start, up to 15 minutes later; links
  rest until their port is open, and the node's clock stands still meanwhile. Links over TCP
  (convers) are not kept.
- `convers` – the convers server of PaxNet, sans-I/O: users with their commands (`user`),
  channels, and the protocol of ppconvers between servers (`server`: routes, loops, link times);
  text as one character per byte (`text`). Written from the observed behaviour only: conversd
  has no free license, never take code or texts from it.
- `ax25` – AX.25 layer 2, sans-I/O (caller feeds frames and time). Behaviour reproduces
  TheFirmware 2.7b; deviations are documented on `Engine`. Scenario tests in `tests/scenarios.rs`.
  For the node (`set_node_calls`): connects through a call, links under foreign calls
  (`connect_as`), every PID; tests in `tests/node.rs`. `engine/master.rs` is the DAMA master
  (`set_dama_master`), `engine/short.rs` FlexNet's header compression (`set_compression`); devices
  let its short frames pass (`is_long_enough`).
- `devices` – AXUDP and AXIP (`axip`: IP protocol 93, IPv4; the device thread of `axudp` over
  `Carrier::Ip`, all devices on one raw socket and told apart by the partner's address alone; the
  raw socket needs an administrator on Windows, `CAP_NET_RAW` on Linux, root on macOS, and no
  service has it by default: `Detail::RawSocketDenied`, opt-in comment in the systemd unit; its
  test with a real raw socket is ignored), IPKISS (`ipkiss`: a radio port of a TNC4e on the
  network, on the same device thread with `Peer::tnc`, which sends the TNC its parameters as
  packets shorter than a frame; those recorded from (X)NET, untested with a real TNC so far), KISS,
  6PACK, SRP (`srp`: the ring of TNCs that (X)NET
  drives as SRPM, a device per port on one serial line, one of them asks for the state; its
  frames are those recorded from (X)NET, untested with a real TNC so far), AATiS USB modems (HID via `hidapi`), Direwolf (KISS over
  TCP), AGWPE (`agwpe`: a TNC kind over TCP that exchanges raw frames only, layer 2 stays in the
  core; untested with a real server so far), the soundmodem (`soundmodem`: a TNC kind
  whose link is the sound card, samples as 16-bit LE bytes; PTT in `ptt`: RTS/DTR, CM108
  GPIO, Icom's CI-V in `civ`, each interface opened once for all modems that key over it; `air`:
  soundmodems on one transceiver share the DCD and take turns sending), hostmode, FlexNet.
  Protocol logic is sans-I/O (`fcs`, `axudp`, `axip`, `ipkiss`, `kiss`, `sixpack`, `srp`, `aatis`, `agwpe`); I/O runs in
  per-device threads talking via channels (`DeviceEvent`).
- `soundmodem` – AFSK 300/1200 and G3RUH 9600 modulator and demodulator with HDLC, FX.25 and
  IL2P (`rs`: Reed-Solomon; FX.25 and IL2P checked against the vectors of their published
  specifications), sans-I/O (samples in, frames out). Written from published descriptions only (MIT): never take code
  or constants from Dire Wolf or its ports (GPL). Tests run every mode through generated
  signals with noise, twist and clock offset; `tests::tune` and `tests::tune_cd` (ignored; the
  latter counts frames on the WA8LMF TNC Test CD, its BIN image named by `PAXON_TNC_CD`)
  compare variants of the AFSK demodulator.
- `flexnet-api` / `flexnet-helper` – the FlexNet kernel trait, the `flxapi32.dll` binding and the
  stdin/stdout pipe protocol to the 32-bit helper `paxon-flexnet.exe`.
- `transfer` – AutoBIN, DIDADIT, YAPP, 7Plus, GoText, text, BinSplit; sans-I/O, driven by the
  connection through `Transfer` and the returned `Action`s.
- `services` – remote commands, sounds (rodio), notifications of the system (`notify`: the
  notification area on Windows, D-Bus without a crate on Linux, `UNUserNotificationCenter` in
  the bundle on macOS; the program's side is `paxon/src/app/notes.rs`) and PGP via `gpg`. Its feature `services/audio`
  switches on all sound: the player's and the sound card's; without it both are stubs.
- `soundcard` – recording and playing for the soundmodem (cpal through rodio, feature
  `soundcard/audio`, which `services/audio` turns on); a device is opened once and shared by the
  soundmodems on it, each on its channel (`share`). cpal's `alsa` 0.11 is a patched copy in
  `third_party/alsa` (`[patch.crates-io]`, outside the workspace, not formatted): on 32-bit ARM
  its status timestamps are the 16-byte timespecs of libasound2t64 (`pcm.rs`, `time64`). It
  goes once cpal brings alsa 0.12 from crates.io.
- `pxtext` – text as Paxon sends it: Windows-1252 (`to_ansi`), the control characters of
  input lines (`expand_control_chars`), `wrap_text`, `REMOTE_PROMPT`.
- `tempname` – new files with unique names (`create_new`) and `TempFile`, deleted on drop
  (BinSplit parts, incomplete received files, gpg's files).
- `locale` – the user's regional settings (Windows, else the POSIX locale) and Delphi's
  `FormatDateTime`, for the timestamp lines, `//dir` and the console's hints.
- `stationdb` – station database (JSON file, import/export of the old OLE compound file).
- `delphi` – formats of the Delphi version that several crates share (`comma_text`: the
  comma lists of `TStrings.CommaText`); `cp1252` – Windows-1252.
- `paxtypes` – the types that `config`, `stationdb`, `services` and `paxcore` share, one each
  (`StationType`, `IncomingConnect`, `BinaryProtocol`, `SoundEvent` with `DEFAULT_SOUNDS`,
  `Signal`, `Announcement`, `TextKind`, `Callsign`: the rules of a callsign, which `ax25` and the
  station database's keys follow, `strip_ssid`); serialized in lower case, `number`/`from_number` for the numbers
  of the Delphi version. The crates re-export them under their old paths
  (`config::StationType`, `paxcore::StationType`).
- `config` – the settings in four files (`store.rs`), one `Config` in memory: the core's
  `paxon.toml` and `state.toml` (its run state: saved connections, database check) and the
  window's `client.toml` (look, sounds, notifications, splash, update check: `CLIENT_SETTINGS`) and
  `client.state.toml` (windows, history: `CLIENT_STATE`); another settings file
  `<stem>.toml` has `<stem>.state.toml`, `<stem>.client.toml`, ... (`state_path`,
  `client_path`). `save` writes all, `save_core`/`save_client` one side; the core's first
  save splits a file of before (kept as `.bak`). With a core of its own the window takes the
  core's settings from it (`Command::CoreSettings`) and gives changes back
  (`PutCoreSettings`). Also the import of the Delphi registry settings / `.reg` files.
- `i18n` – text catalogs.
- `proto` – the protocol between core and clients: prelude, Noise `NNpsk0` (`snow`), `Hello`,
  the envelopes `ToCore`/`ToClient`, each unit one binary WebSocket message (`wire`, `ws`: own
  RFC 6455 layer with the Origin check; a message in Noise pieces whose last one is marked),
  generic over the messages so that it builds for `wasm32-unknown-unknown` (CI checks it);
  `stream` runs it blocking over any message transport.
- `proto-ts` – the TypeScript of the protocol between core and clients
  (`ts/paxon-protocol.ts`) and of the relay's (`ts/paxon-relay.ts`) for Paxon Remote (the app,
  its own repository; it takes the files from here): the types of the messages read from the
  Rust source with syn as serde writes them (`model`: `tag`, `rename_all`, `default`,
  `skip_serializing_if`, `flatten`, `into`, the `with` modules; a new `with` module or a type
  with an `impl Serialize` of its own needs an entry there), and the constants from the crates,
  written as the app's `biome format` writes them (`emit`: tabs, single quotes, 256 columns).
  Prelude, Noise, pieces and tickets are written by hand in the app. Its tests check that the
  files are current and that every golden message of `proto`, `paxcore` and the relay fits the
  types, each variant of `Command`, `Event`, `ToRelay` and `FromRelay` at least once. Not
  shipped.
- `paxon-relay` – the relay server (binary `paxon-relay`, not in the program's packages; its own
  version and releases, see "Releasing the relay"; Linux archive with the systemd unit,
  `packaging/relay/build.sh`): a
  core behind NAT and its clients connect outward over WebSockets, the relay pairs them by
  core ID and ticket and passes the end-to-end encrypted bytes through. `protocol` (login with
  an Ed25519 signature, tickets, `Incoming`, golden tests) builds without the server
  (`default-features = false`, also for wasm32); the server (feature `server`) is the one
  async part of the workspace (tokio, `tokio-tungstenite`), all state in memory. It speaks
  plain WebSockets only (TLS is a reverse proxy's); requests without an upgrade get `/health`,
  a page with the version at `/`, else 404. Tests run it on localhost with a synchronous fake
  core and clients (`tests/relay.rs`). The public relay `wss://relay.paxon.app` (preset in
  the core switcher's Reachable from other computers) runs on Ulf's server jack behind Apache; its setup is described in
  `D:\HKS-Server`, `standorte/hetzner-ex52/vms/jack.md`, section „paxon-relay“. Its privacy
  policy is on paxon.app (`D:\Paxon-Web`, `datenschutz.html#relay`; the dialog links to it while
  the public relay is chosen, `remote_dlg::privacy_url`): what the relay keeps and logs must stay
  as described there. Notifications (`server/push.rs`) go on to Firebase Cloud Messaging with
  the service account of `[push]`, without one the relay offers none (`LoggedIn.push`); it
  keeps neither tokens nor contents. `.github/workflows/watch.yml` checks it (`/health`, its page) and the
  certificates of relay.paxon.app and paxon.app (14 days left at least) every half hour; a
  failed run is the alarm.
- `update` – the check for new versions on GitHub (the program's only use of the web, after the
  user's consent: `general.update_check`), the download checked against the release's
  `SHA256SUMS.txt` and the installation (Windows installer `/S /RELAUNCH`, AppImage, macOS
  app; the Linux packages: `paxon_link::packages`); the program side is `paxon/src/app/updates.rs`. Asset names must match `release.yml`.

### Forms and texts

A form module has a `pub mod id` with the control names as constants and a
`build(lang, fonts) -> Control` that lays out the controls with pixel coordinates (first taken
from the Delphi DFM; they may change); `forms::by_name` / `ALL` register every form (needed for
`--render` and the form tests). Logic refers to controls by the `id` constants, never by string
literals.

Texts live in `crates/i18n/texts/{de,en,fr,es,it,pt,nl}.toml`; `build.rs` turns them into constants
(`[form.send_file_parts] file-name` → `i18n::form::send_file_parts::FILE_NAME`). German is the
source language: every key must exist in `de.toml`; missing translations fall back to German.
Each language uses one term per German term throughout. French puts a non-breaking space
(` `) before `: ; ? !`, except in texts sent to other stations (`[remote]`, `[texts]`), which
take a plain space.
Placeholders `{}`, `{0}`, `{:02}` etc. are formatted by `crates/i18n/src/format.rs`. Use
`i18n::tr!` for texts in the current language.

Resources (console font `Paxon.fon` with the sizes 8x12 and 8x9, images, icons) are in
`resources/` and embedded by `crates/paxon/build.rs`; the images of the command bar and menus
are SVG files `resources/toolbar/NN-name.svg` (NN: index in the image list; their brief in
`PROMPT.md` there), and so are the other images in `resources/images` (image lists as
folders of `NN-name.svg`, pictures, button glyphs `glyph-<name>.svg`; brief in `PROMPT.md`
there; only the logo stays the JPEG `Logo.jpg`, its SVG draft in `resources/drafts`), rendered for the display scale by `widgets::vector` (resvg); the modern
console font "Paxon Modern" (`resources/fonts/PaxonModern.ttf`: IBM Plex Mono Medium with the
alternates of its stylistic sets ss02/05/06/08 in the character map, made by
`Tools/MakeModernTtf.py` of the Delphi tree; SIL OFL, its license shipped in every package) is
embedded by `crates/widgets/src/font.rs`, and so is Selawik (`resources/fonts/Selawik*.ttf`,
Microsoft's OFL stand-in for Segoe UI, name reserved: never modify the files), which draws the
program's dialogs and menus where the system has no Segoe UI. Segoe UI is never shipped or
committed.

### Version

The product version is set only in the root `Cargo.toml`: `version = "4.0.4056"` in
`[workspace.package]` (MAJOR.MINOR.BUILD; every crate but `paxon-relay` inherits it).
`crates/paxon-base/src/version.rs` derives `VERSION`, `BUILD`, `RELEASE` and `PRODUCT` from
`CARGO_PKG_VERSION_*`;
`packaging/version.sh` and `version.ps1` parse the line (keep it a plain `version = "…"` line
in that section). Release tag `vVERSION.BUILD`. A version bump also updates `Cargo.lock` (run
`cargo metadata` once; CI builds with `--locked`) and touches `packaging/arch/PKGBUILD`/
`.SRCINFO`, the newest `<release>` in `packaging/linux/app.paxon.Paxon.metainfo.xml` and needs a new `packaging/whats-new/VERSION.BUILD.md` (the "What's new" of the release notes); the release workflow
checks only the metainfo, not `PKGBUILD`/`.SRCINFO`. `README.md` and `README.de.md` name the
version too (`crates/paxon/tests/version.rs` checks both).

### Making a release

`X.Y.Z` is the new version (MAJOR.MINOR.BUILD), `OLD` the previous one.

1. `main` is committed and pushed, CI is green; fmt, Clippy and the workspace tests pass locally.
2. Raise BUILD in the root `Cargo.toml` (the `version` line and the comment above it), then
   `cargo metadata --format-version 1 > /dev/null` to update `Cargo.lock`, and
   `PAXON_BLESS=1 cargo test -p paxcore --release --locked --test wire` (the settings in the
   recorded messages carry the version).
3. Replace `OLD` by `X.Y.Z` (and the file version `4.0.0.<old build>` by the new one) in
   `README.md`, `README.de.md` and this file; `cargo test -p paxon --release --test version`
   checks the READMEs. The first release of a year also raises `copyright_year!` in
   `crates/paxon-base/src/version.rs` and the copyright "1996-YYYY" in `LICENSE.md`, the READMEs,
   `packaging/README.txt`, `packaging/linux/build.sh`, `packaging/macos/Info.plist`,
   `packaging/windows/paxon.nsi`, `License-*.txt` and `lang-*.nsh` there (the same test checks them against the date of the newest release in the metainfo).
4. Add `<release version="X.Y.Z" date="YYYY-MM-DD">` with its `<url>` (pattern of the entry
   below) on top of `<releases>` in `packaging/linux/app.paxon.Paxon.metainfo.xml`.
5. Write `packaging/whats-new/X.Y.Z.md`: the user-visible changes since `vOLD`
   (`git log vOLD..HEAD --oneline`), one English bullet each, in the style of the previous
   files (menu paths with ›, wrapped at about 95 columns). Put the same bullets on top of
   `CHANGELOG.md` (every release, newest first) under `## Paxon NT X.Y.Z (Build Z, YYYY-MM-DD)`,
   and their German translation in `CHANGELOG.de.md` under the same heading, with the program's
   German names of menus and dialogs (`crates/i18n/texts/de.toml`).
6. Commit "Version X.Y.Z", push `main`, then `git tag vX.Y.Z` and `git push origin vX.Y.Z`.
   The tag starts `release.yml` (it fails if the tag, `Cargo.toml`, the metainfo or the
   whats-new file disagree).
7. Wait for the "Release" run (`gh run watch <id> --exit-status`). The draft release must hold
   28 files (`release.yml` counts them): Windows setup and zip (x64, Windows 7 x86), macOS
   dmg, Linux tar.gz (x86_64, aarch64, i686, armv7), the .debs of `paxon` and `paxon-core`
   (amd64, arm64, i386, armhf), their .rpms and Arch packages (x86_64, aarch64), AppImage (x86_64, aarch64)
   and `SHA256SUMS.txt`. Every Windows, macOS, tar.gz and AppImage package holds both
   programs, `paxon` and `paxon-core`.
8. Publish only when Ulf asks: `gh release edit vX.Y.Z --draft=false --latest`. That starts
   `homebrew.yml` (the cask follows) and `arch-pkgbuild.yml` (commits "Arch: PKGBUILD for
   X.Y.Z" to `main`: `pkgver` and the tag archive's checksum in `packaging/arch/PKGBUILD` and
   `.SRCINFO`; pull afterwards), and installed programs offer the update.
9. Afterwards update the release line at the top of `docs/OFFEN.md`.

Installing locally on Windows: `pwsh -File packaging/windows/build.ps1` builds
`out\Paxon-X.Y.Z-windows-x64-setup.exe`; run it elevated with `/S` (silent).

### Releasing the relay

The relay has its own version (`version` in `crates/paxon-relay/Cargo.toml`, MAJOR.MINOR.PATCH,
not the workspace's) and is released only when it changed, apart from the program: tag
`relay-vR` (R its version, e.g. `relay-v1.0.0`). Its protocol version
(`paxon_relay::protocol::VERSION`) is a third, independent number.

1. `main` is committed and pushed, CI is green. Raise `version` in
   `crates/paxon-relay/Cargo.toml` (PATCH for fixes, MINOR for new things, MAJOR when old cores
   or clients can no longer use it), then `cargo metadata --format-version 1 > /dev/null`.
2. Commit "Relay R", push `main`, then `git tag relay-vR` and `git push origin relay-vR`. The
   tag starts `relay.yml` (it fails if tag and `Cargo.toml` disagree), which runs the checks and
   makes a draft release "Paxon relay R" with 3 files: `paxon-relay-R-linux-x86_64.tar.gz`,
   `-aarch64.tar.gz` and `SHA256SUMS.txt` (notes from `packaging/relay/release-notes.md`).
3. Publish only when Ulf asks: `gh release edit relay-vR --draft=false --latest=false` (never
   the latest release: installed programs look there for theirs; `homebrew.yml` and
   `arch-pkgbuild.yml` pass over `relay-v` tags). GitHub made relay 1.0.0 the latest release
   all the same: check `gh api repos/udvlp/Paxon-NT/releases/latest --jq .tag_name` and give
   the program's newest full release the mark back (`gh release edit vX.Y.Z --latest`).
4. Update the public relay on jack (`ssh jack`): the binary from
   `paxon-relay-R-linux-x86_64.tar.gz` to `/usr/local/bin/paxon-relay`, then
   `systemctl restart paxon-relay`; `https://relay.paxon.app/` then names the new version.

## Conventions

- Code, comments, commit messages and README are English; commit subjects are short
  descriptive sentences without prefix ("macOS: no endless loop while ...").
- `README.de.md` is the German translation of `README.md`; every change to `README.md`
  (version bumps included) is made in `README.de.md` in the same commit. The same goes for
  `CHANGELOG.md` and `CHANGELOG.de.md`, `PAXNET.md` and `PAXNET.de.md`.
- LF line endings everywhere (`.gitattributes`), except `*.cmd`/`*.bat`.
- `docs/` (gitignored, German) holds the local planning notes: `PLAN.md`, `OFFEN.md` (open
  points and decisions waiting for Ulf), `Core.md` (core and window, protocol, relay, service),
  `handoff-node.md` (PaxNet; its reports in `node/`). `out/` is gitignored build/render output.
