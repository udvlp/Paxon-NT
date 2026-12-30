//! The menu entry and icon of an AppImage (Linux). A desktop shows a window's icon from the
//! desktop file its app ID names (`paxon`); a package installs one, an AppImage that is only
//! started does not, and GNOME then shows none (it takes no icon from the window). Started as
//! an AppImage (`$APPIMAGE`), Paxon NT therefore writes `paxon.desktop` with the AppImage as
//! its program and the icon into the user's data folder (`~/.local/share`), as many AppImages
//! do. It leaves them alone where a package has installed Paxon or the user has a
//! `paxon.desktop` of their own (`install.sh` of the tar.gz); one it wrote itself follows the
//! AppImage when it has moved.

use std::path::{Path, PathBuf};

/// The desktop file of the packages, the `Exec` line replaced.
const DESKTOP: &str = include_str!("../../../packaging/linux/paxon.desktop");

/// Marks a desktop file as written by the AppImage.
const MARKER: &str = "X-Paxon-AppImage=true";

/// The icons written, by size.
const ICONS: [(u32, &[u8]); 2] = [
    (128, include_bytes!("../../../resources/icons/paxon-128.png")),
    (256, include_bytes!("../../../resources/icons/paxon-256.png")),
];

/// The files to write for the AppImage `appimage` (an absolute path): the desktop file and the
/// icons below `data_home` that are missing or differ. None where `data_dirs` (the system's
/// data folders) hold a `paxon.desktop` or `data_home` one not written by an AppImage. `read`
/// gives a file's content, None when it is not there.
pub fn plan(
    appimage: &Path,
    data_home: &Path,
    data_dirs: &[PathBuf],
    read: impl Fn(&Path) -> Option<Vec<u8>>,
) -> Vec<(PathBuf, Vec<u8>)> {
    let Some(exec) = appimage.to_str().filter(|_| appimage.is_absolute()) else {
        return Vec::new();
    };
    if data_dirs.iter().any(|d| read(&d.join("applications/paxon.desktop")).is_some()) {
        return Vec::new();
    }
    let desktop_path = data_home.join("applications/paxon.desktop");
    let old = read(&desktop_path);
    if old.as_ref().is_some_and(|o| !String::from_utf8_lossy(o).lines().any(|l| l == MARKER)) {
        return Vec::new();
    }
    let mut files = vec![(desktop_path, desktop_entry(exec).into_bytes())];
    for (size, png) in ICONS {
        let path = data_home.join(format!("icons/hicolor/{size}x{size}/apps/paxon.png"));
        files.push((path, png.to_vec()));
    }
    files.retain(|(path, content)| read(path).as_deref() != Some(content.as_slice()));
    files
}

/// The desktop file with `exec` (the AppImage) as its program.
fn desktop_entry(exec: &str) -> String {
    let mut out = String::new();
    for line in DESKTOP.lines() {
        if line.starts_with("Exec=") {
            out.push_str(&format!("Exec={}\n", exec_argument(exec)));
            out.push_str(&format!("TryExec={}\n", string_value(exec)));
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.push_str(MARKER);
    out.push('\n');
    out
}

/// A value of type string: backslash, newline and tab escaped.
fn string_value(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\n', "\\n").replace('\t', "\\t")
}

/// One argument of `Exec`: in double quotes where it has a reserved character (`"`, `` ` ``,
/// `$` and `\` escaped inside), `%` doubled, then escaped as a string value (Desktop Entry
/// Specification, "The Exec key").
fn exec_argument(arg: &str) -> String {
    const RESERVED: &str = " \t\n\"'\\><~|&;$*?#()`";
    let arg = arg.replace('%', "%%");
    let quoted = if arg.chars().any(|c| RESERVED.contains(c)) {
        let mut q = String::from("\"");
        for c in arg.chars() {
            if matches!(c, '"' | '`' | '$' | '\\') {
                q.push('\\');
            }
            q.push(c);
        }
        q.push('"');
        q
    } else {
        arg
    };
    string_value(&quoted)
}

/// Writes the menu entry and icon of an AppImage (see the module), if Paxon NT runs as one.
/// Errors are left: without the entry the program works as before.
pub fn integrate() {
    let Some(appimage) = std::env::var_os("APPIMAGE").map(PathBuf::from) else { return };
    let Some(data_home) = dirs::data_dir() else { return };
    let data_dirs: Vec<PathBuf> = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".to_string())
        .split(':')
        .filter(|d| Path::new(d).is_absolute())
        .map(PathBuf::from)
        .collect();
    for (path, content) in plan(&appimage, &data_home, &data_dirs, |p| portable::fs::read(p).ok()) {
        let _ = write(&path, &content);
    }
}

/// Writes `content` to `path` through a file next to it, so that a reader never sees half.
fn write(path: &Path, content: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        portable::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp-paxon");
    portable::fs::write(&tmp, content)?;
    portable::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn read_from(files: &HashMap<PathBuf, Vec<u8>>) -> impl Fn(&Path) -> Option<Vec<u8>> + '_ {
        |p| files.get(p).cloned()
    }

    fn system() -> Vec<PathBuf> {
        vec![PathBuf::from("/usr/local/share"), PathBuf::from("/usr/share")]
    }

    #[test]
    fn an_appimage_gets_its_entry_and_icons() {
        let home = Path::new("/home/u/.local/share");
        let app = Path::new("/home/u/Apps/Paxon-4.0.4016-x86_64.AppImage");
        let files = HashMap::new();
        let plan = plan(app, home, &system(), read_from(&files));
        let paths: Vec<_> = plan.iter().map(|(p, _)| p.to_str().unwrap()).collect();
        assert_eq!(
            paths,
            [
                "/home/u/.local/share/applications/paxon.desktop",
                "/home/u/.local/share/icons/hicolor/128x128/apps/paxon.png",
                "/home/u/.local/share/icons/hicolor/256x256/apps/paxon.png",
            ]
        );
        let desktop = String::from_utf8(plan[0].1.clone()).unwrap();
        assert!(desktop.starts_with("[Desktop Entry]\n"));
        assert!(desktop.contains(&format!("\nExec={}\n", app.display())));
        assert!(desktop.contains(&format!("\nTryExec={}\n", app.display())));
        assert!(desktop.contains("\nIcon=paxon\n"));
        assert!(desktop.contains("\nStartupWMClass=paxon\n"));
        assert!(desktop.ends_with("X-Paxon-AppImage=true\n"));
        assert!(!desktop.contains("Exec=paxon"));

        // written once, nothing more to do; moved, only the entry follows
        let files: HashMap<_, _> = plan.into_iter().collect();
        assert!(super::plan(app, home, &system(), read_from(&files)).is_empty());
        let moved = Path::new("/opt/Paxon.AppImage");
        let again = super::plan(moved, home, &system(), read_from(&files));
        assert_eq!(again.len(), 1);
        assert!(String::from_utf8_lossy(&again[0].1).contains("Exec=/opt/Paxon.AppImage\n"));
    }

    #[test]
    fn a_package_or_an_own_entry_is_left_alone() {
        let home = Path::new("/home/u/.local/share");
        let app = Path::new("/home/u/Paxon.AppImage");
        let mut files = HashMap::new();
        files.insert(PathBuf::from("/usr/share/applications/paxon.desktop"), b"x".to_vec());
        assert!(plan(app, home, &system(), read_from(&files)).is_empty());
        let mut files = HashMap::new();
        let own = "[Desktop Entry]\nExec=/home/u/paxon/paxon\n";
        files.insert(home.join("applications/paxon.desktop"), own.as_bytes().to_vec());
        assert!(plan(app, home, &system(), read_from(&files)).is_empty());
        // a relative path is no AppImage to name
        assert!(plan(Path::new("Paxon.AppImage"), home, &system(), |_| None).is_empty());
    }

    #[test]
    fn exec_quotes_as_the_specification_says() {
        assert_eq!(exec_argument("/opt/Paxon.AppImage"), "/opt/Paxon.AppImage");
        assert_eq!(exec_argument("/home/u/My Apps/P.AppImage"), "\"/home/u/My Apps/P.AppImage\"");
        assert_eq!(exec_argument("/a/100%/p"), "/a/100%%/p");
        // `$` escaped inside the quotes, that backslash escaped again as a string value
        assert_eq!(exec_argument("/a/$x/p"), "\"/a/\\\\$x/p\"");
        assert_eq!(exec_argument("/a\\b"), "\"/a\\\\\\\\b\"");
        assert_eq!(string_value("/a\\b"), "/a\\\\b");
    }
}
