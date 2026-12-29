use super::*;

fn setup(scope: Scope, program: &str, config: Option<&str>, listen: Option<&str>) -> Setup {
    Setup {
        scope,
        program: program.into(),
        config: config.map(PathBuf::from),
        listen: listen.map(String::from),
    }
}

/// The Linux system service as the packages install it.
fn packaged_system() -> Setup {
    let config = format!("{LINUX_DATA}/{SETTINGS_FILE}");
    setup(Scope::System, LINUX_PROGRAM, Some(&config), None)
}

#[test]
fn the_service_runs_with_its_settings() {
    let user = setup(Scope::User, "/usr/bin/paxon-core", None, None);
    assert_eq!(user.args(), ["--service"]);
    assert_eq!(user.settings(), None);
    let system = setup(Scope::System, "/usr/bin/paxon-core", None, Some("0.0.0.0:4711"));
    let config = system_config().to_string_lossy().into_owned();
    assert_eq!(system.args(), ["--service", "--config", &config, "--listen", "0.0.0.0:4711"]);
    assert!(system_config().ends_with(SETTINGS_FILE));
    if cfg!(windows) {
        assert!(system_data().ends_with(WINDOWS_DATA));
    } else if cfg!(target_os = "macos") {
        assert_eq!(system_data(), Path::new(MAC_DATA));
    } else {
        assert_eq!(system_data(), Path::new(LINUX_DATA));
    }
    let own = setup(Scope::System, "p", Some("/srv/x.toml"), None);
    assert_eq!(own.args(), ["--service", "--config", "/srv/x.toml"]);
}

#[test]
fn arguments_are_quoted_for_windows() {
    assert_eq!(quote_windows("plain"), "plain");
    assert_eq!(quote_windows(""), "\"\"");
    assert_eq!(quote_windows(r"C:\Program Files\Paxon"), r#""C:\Program Files\Paxon""#);
    // backslashes before a quote and at the end are doubled
    assert_eq!(quote_windows(r#"a "b" c\"#), r#""a \"b\" c\\""#);
    assert_eq!(quote_windows(r"C:\no space\"), r#""C:\no space\\""#);
    let s = setup(
        Scope::System,
        r"C:\Program Files\Paxon\paxon-core.exe",
        Some(r"C:\ProgramData\Paxon NT\paxon.toml"),
        None,
    );
    assert_eq!(
        s.windows_command_line(),
        r#""C:\Program Files\Paxon\paxon-core.exe" --service --config "C:\ProgramData\Paxon NT\paxon.toml""#
    );
}

#[test]
fn arguments_are_quoted_for_systemd() {
    assert_eq!(quote_systemd("/usr/bin/paxon-core"), "/usr/bin/paxon-core");
    assert_eq!(quote_systemd("/home/a b/Paxon.AppImage"), "\"/home/a b/Paxon.AppImage\"");
    assert_eq!(quote_systemd("50%"), "50%%");
    assert_eq!(quote_systemd("$HOME"), "$$HOME");
    assert_eq!(quote_systemd(r#"a"b\c"#), r#""a\"b\\c""#);
    assert_eq!(escape_xml(r#"<a & 'b' "c">"#), "&lt;a &amp; &apos;b&apos; &quot;c&quot;&gt;");
}

#[test]
fn the_system_unit_runs_hardened_under_its_account() {
    let u = packaged_system().systemd_unit(false);
    for line in [
        "Type=notify",
        "ExecStart=/usr/bin/paxon-core --service --config /var/lib/paxon/paxon.toml",
        "User=paxon",
        "StateDirectory=paxon",
        "Restart=on-failure",
        "RestartSec=5",
        "RestartMaxDelaySec=30",
        "WatchdogSec=30",
        "TimeoutStopSec=40",
        "CapabilityBoundingSet=",
        "ProtectSystem=strict",
        "ProtectHome=read-only",
        "PrivateTmp=yes",
        "WantedBy=multi-user.target",
    ] {
        assert!(u.lines().any(|l| l == line), "{line} missing in\n{u}");
    }
    assert!(!u.contains(MARK));
    assert!(!u.lines().any(|l| l.starts_with("ReadWritePaths=")));
    // the right AXIP needs is told, not given
    assert!(u.lines().any(|l| l == "# AmbientCapabilities=CAP_NET_RAW"));
    assert!(!u.lines().any(|l| l.starts_with("AmbientCapabilities=")));
    // settings elsewhere: writable there; an AppImage's path with a space quoted
    let own = setup(Scope::System, "/opt/my apps/Paxon.AppImage", Some("/srv/paxon/x.toml"), None);
    let u = own.systemd_unit(true);
    assert!(u.contains(MARK));
    assert!(u.lines().any(|l| l == "ReadWritePaths=/srv/paxon"));
    assert!(u.contains("ExecStart=\"/opt/my apps/Paxon.AppImage\" --service --config"));
}

#[test]
fn an_appimage_is_a_service_of_the_user_only() {
    assert!(can_run(Scope::System, true).is_err());
    can_run(Scope::User, true).unwrap();
    can_run(Scope::System, false).unwrap();
}

#[test]
fn the_user_unit_runs_in_the_users_account() {
    let u = setup(Scope::User, LINUX_PROGRAM, None, None).systemd_unit(false);
    assert!(u.lines().any(|l| l == "ExecStart=/usr/bin/paxon-core --service"));
    assert!(u.lines().any(|l| l == "WantedBy=default.target"));
    assert!(u.lines().any(|l| l == "Type=notify"));
    for absent in ["User=", "StateDirectory=", "ProtectSystem=", "network-online"] {
        assert!(!u.contains(absent), "{absent} in\n{u}");
    }
}

#[test]
fn launchd_gets_a_property_list() {
    let agent = setup(Scope::User, "/Applications/Paxon.app/Contents/MacOS/paxon-core", None, None);
    let p = agent.launchd_plist(false, true);
    assert!(p.contains("<string>app.paxon.core</string>"));
    assert!(p.contains("<string>/Applications/Paxon.app/Contents/MacOS/paxon-core</string>"));
    assert!(p.contains("<string>--service</string>"));
    assert!(p.contains("<key>SuccessfulExit</key>\n\t\t<false/>"));
    assert!(p.contains(MARK));
    assert!(!p.contains("UserName"));
    assert!(!p.contains("BundleProgram"));
    let bundled = agent.launchd_plist(true, false);
    assert!(
        bundled.contains("<key>BundleProgram</key>\n\t<string>Contents/MacOS/paxon-core</string>")
    );
    assert!(!bundled.contains("/Applications"));
    let daemon = setup(Scope::System, "/x/paxon-core", Some("/Library/A & B/p.toml"), None);
    let p = daemon.launchd_plist(false, true);
    assert!(p.contains("<key>UserName</key>\n\t<string>_paxon</string>"));
    assert!(p.contains("<string>/Library/A &amp; B/p.toml</string>"));
}

#[test]
fn the_windows_task_starts_at_the_logon_without_a_time_limit() {
    let s = setup(Scope::User, r"C:\Program Files\Paxon\paxon-core.exe", None, Some("[::1]:0"));
    let x = s.windows_task_xml(r"PC\ulf");
    assert!(x.contains("<UserId>PC\\ulf</UserId>"));
    assert!(x.contains("<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>"));
    assert!(x.contains("<LogonType>InteractiveToken</LogonType>"));
    assert!(x.contains("<Command>C:\\Program Files\\Paxon\\paxon-core.exe</Command>"));
    assert!(x.contains("<Arguments>--service --listen [::1]:0</Arguments>"));
    assert!(x.contains(MARK));
}

#[test]
fn the_linux_system_service_has_its_account_and_folder() {
    let s = sysusers(false);
    assert!(s.lines().any(|l| l == "u paxon - \"Paxon NT core\" /var/lib/paxon"));
    for g in ["dialout", "uucp", "audio", "plugdev"] {
        assert!(s.lines().any(|l| l == format!("m paxon {g}")), "{g}");
    }
    assert!(tmpfiles(false).lines().any(|l| l == "d /var/lib/paxon 0750 paxon paxon -"));
    assert!(sysusers(true).contains(MARK) && tmpfiles(true).contains(MARK));
}

/// The files of the packages are those the program would write (`PAXON_BLESS=1` rewrites
/// them).
#[test]
fn the_packaged_files_are_the_generated_ones() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging");
    let user = setup(Scope::User, LINUX_PROGRAM, None, None);
    let files = [
        ("linux/paxon-core.service", packaged_system().systemd_unit(false)),
        ("linux/paxon-core.user.service", user.systemd_unit(false)),
        ("linux/paxon-core.sysusers", sysusers(false)),
        ("linux/paxon-core.tmpfiles", tmpfiles(false)),
        ("linux/paxon-core-update.path", update_path_unit()),
        ("linux/paxon-core-update.service", update_service_unit()),
        ("macos/app.paxon.core.plist", user.launchd_plist(true, false)),
    ];
    let bless = std::env::var_os("PAXON_BLESS").is_some();
    for (name, text) in files {
        let path = root.join(name);
        if bless {
            std::fs::write(&path, &text).unwrap();
        }
        let there = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
        assert_eq!(there, text, "{name} differs: PAXON_BLESS=1 rewrites it");
    }
}

#[test]
fn the_written_files_alone_are_removed() {
    let dir = tempfile::tempdir().unwrap();
    let ours = dir.path().join("sub/ours.service");
    write_file(&ours, &setup(Scope::User, "p", None, None).systemd_unit(true)).unwrap();
    let theirs = dir.path().join("theirs.service");
    std::fs::write(&theirs, "[Service]\n").unwrap();
    assert!(remove_written(&ours).unwrap());
    assert!(!ours.exists());
    assert!(!remove_written(&theirs).unwrap());
    assert!(theirs.exists());
    assert!(!remove_written(&dir.path().join("none")).unwrap());
}

#[cfg(target_os = "linux")]
#[test]
fn systemd_is_notified() {
    use std::os::unix::net::UnixDatagram;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("notify");
    let socket = UnixDatagram::bind(&path).unwrap();
    notify::send_to(&path.to_string_lossy(), "READY=1").unwrap();
    let mut buf = [0u8; 64];
    let n = socket.recv(&mut buf).unwrap();
    assert_eq!(&buf[..n], b"READY=1");
    // an abstract socket
    let name = format!("paxon-test-{}", std::process::id());
    use std::os::linux::net::SocketAddrExt;
    let addr = std::os::unix::net::SocketAddr::from_abstract_name(name.as_bytes()).unwrap();
    let socket = UnixDatagram::bind_addr(&addr).unwrap();
    notify::send_to(&format!("@{name}"), "WATCHDOG=1").unwrap();
    let n = socket.recv(&mut buf).unwrap();
    assert_eq!(&buf[..n], b"WATCHDOG=1");
    let me = std::process::id().to_string();
    let every = notify::watchdog_interval(Some("30000000"), Some(&me));
    assert_eq!(every, Some(std::time::Duration::from_secs(15)));
    assert_eq!(notify::watchdog_interval(Some("30000000"), None), every);
    assert_eq!(notify::watchdog_interval(Some("30000000"), Some("1")), None);
    assert_eq!(notify::watchdog_interval(None, None), None);
    assert_eq!(notify::watchdog_interval(Some("0"), None), None);
}

/// Not started by the service control manager, `--service` runs the core as it is.
#[cfg(windows)]
#[test]
fn outside_the_service_manager_the_core_runs_as_it_is() {
    let ran = run_as(true, || Err("ran".into()));
    assert_eq!(ran, Err("ran".into()));
    // asking needs no rights
    let said = manage(Manage::Status, &setup(Scope::System, "p", None, None)).unwrap();
    assert!(said.contains(WINDOWS_NAME), "{said}");
}
