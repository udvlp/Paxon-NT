//! The remote folder as the remote commands see it. Paths are lists of plain names below the
//! remote folder: `resolve` takes a path from the remote station apart and refuses everything that
//! would leave the folder, so a `RemoteFs` never sees "..", drive letters or separators.
//! Links (symbolic links, junctions) inside the folder are not followed.

use std::path::{Path, PathBuf};

use jiff::civil::DateTime;

/// Separator in paths shown to the remote station (on every OS).
pub const DELIM: char = '\\';

/// At most this many entries per listing.
pub const MAX_FILE_COUNT: usize = 1000;

/// A directory entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileEntry {
    pub name: String,
    pub is_dir: bool,
    /// Symbolic link or junction: never listed or followed.
    pub is_link: bool,
    pub size: u64,
    /// Last change in local time.
    pub modified: Option<DateTime>,
}

/// The remote folder. `rel` is a path below it as checked by `resolve` (empty: the folder itself).
pub trait RemoteFs {
    fn is_dir(&self, rel: &[String]) -> bool;
    /// The entry itself is a link (not its parents).
    fn is_link(&self, rel: &[String]) -> bool;
    /// The entries of a folder (without "." and ".."), `None` if it cannot be read.
    fn list(&self, rel: &[String]) -> Option<Vec<FileEntry>>;
    /// The full path of a file that can be opened for reading.
    fn readable(&self, rel: &[String]) -> Option<PathBuf>;
    fn delete(&mut self, rel: &[String]) -> bool;
}

/// A name from the remote station that may be used as one path component.
fn plain_name(s: &str) -> bool {
    !s.is_empty()
        && s != "."
        && s != ".."
        && !s.chars().any(|c| matches!(c, ':' | '<' | '>' | '"' | '|' | '\0'..='\x1f'))
        // Windows drops trailing dots and blanks ("..." or ".. " would name the parent)
        && !s.ends_with(['.', ' '])
}

/// Resolves `path` (separators '/' or '\', "." and "..") below `base`. `None` if the result
/// leaves the remote folder or a component is not a plain name.
pub fn resolve(base: &[String], path: &str) -> Option<Vec<String>> {
    let mut out = base.to_vec();
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                out.pop()?;
            }
            _ if plain_name(part) => out.push(part.to_string()),
            _ => return None,
        }
    }
    Some(out)
}

/// The path for the remote station: components joined with '\', "" for the remote folder.
pub fn display(rel: &[String]) -> String {
    rel.join(&DELIM.to_string())
}

/// True if `rel` or one of its parents below the remote folder is a link.
pub fn contains_link(fs: &dyn RemoteFs, rel: &[String]) -> bool {
    (1..=rel.len()).any(|n| fs.is_link(&rel[..n]))
}

/// Case-insensitive match with '*' and '?' ("*.*" matches every name).
pub fn wildcard_match(pattern: &str, name: &str) -> bool {
    if pattern == "*.*" {
        return true;
    }
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let n: Vec<char> = name.to_lowercase().chars().collect();
    let (mut pi, mut ni) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while ni < n.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == n[ni]) {
            pi += 1;
            ni += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some((pi, ni));
            pi += 1;
        } else if let Some((sp, sn)) = star {
            pi = sp + 1;
            ni = sn + 1;
            star = Some((sp, sn + 1));
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|&c| c == '*')
}

fn has_wildcard(s: &str) -> bool {
    s.contains(['*', '?'])
}

/// Result of `find_remote_files`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The listed folder below the remote folder.
    pub folder: Vec<String>,
    pub wildcard: String,
    pub files: Vec<FileEntry>,
}

/// A folder outside the remote folder, or one reached through a link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessDenied {
    /// The path as requested below the working folder (not the resolved one, which would tell
    /// whether a folder outside exists).
    pub path: String,
}

impl std::fmt::Display for AccessDenied {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&i18n::tr!(i18n::remote::REMOTE_COMMAND_DIR_FOLDER_ACCESS_DENIED, &self.path))
    }
}

impl std::error::Error for AccessDenied {}

/// The files that `path` names below the working folder `wd`: a folder (all its entries) or
/// a file name or wildcard in a folder.
pub fn find_remote_files(
    fs: &dyn RemoteFs,
    wd: &[String],
    path: &str,
) -> Result<Found, AccessDenied> {
    let requested = || {
        let mut s = display(wd);
        s.push(DELIM);
        s.push_str(&path.replace('/', "\\"));
        AccessDenied { path: s.trim_start_matches(DELIM).trim_end_matches(DELIM).to_string() }
    };
    let (folder, wildcard) = match resolve(wd, path) {
        Some(t) if !has_wildcard(path) && fs.is_dir(&t) => (t, "*".to_string()),
        _ => {
            let (dir, name) = match path.rfind(['/', '\\']) {
                Some(i) => (&path[..i], &path[i + 1..]),
                None => ("", path),
            };
            let folder = resolve(wd, dir).ok_or_else(requested)?;
            let name = if name.is_empty() { "*" } else { name };
            (folder, name.to_string())
        }
    };
    if contains_link(fs, &folder) {
        return Err(requested());
    }
    let mut files = Vec::new();
    // "." and ".." as name match nothing; a missing folder gives an empty list
    if wildcard != "."
        && wildcard != ".."
        && let Some(entries) = fs.list(&folder)
    {
        files = entries
            .into_iter()
            .filter(|e| !e.is_link && wildcard_match(&wildcard, &e.name))
            .collect();
        // By name without regard to case, as Delphi since build 3035; the order of the file
        // system is arbitrary outside Windows. Sorted before the limit so that the result
        // does not depend on that order either.
        files.sort_by_cached_key(|e| (e.name.to_lowercase(), e.name.clone()));
        files.truncate(MAX_FILE_COUNT);
    }
    Ok(Found { folder, wildcard, files })
}

/// The remote folder on disk.
#[derive(Clone, Debug)]
pub struct DirFs {
    pub root: PathBuf,
}

impl DirFs {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn path(&self, rel: &[String]) -> Option<PathBuf> {
        // `resolve` checked the names already; check again before touching the disk
        if !rel.iter().all(|s| plain_name(s) && !s.contains(['/', '\\'])) {
            return None;
        }
        let mut p = self.root.clone();
        p.extend(rel);
        Some(p)
    }
}

/// Symbolic links and, on Windows, junctions (both are name surrogates, for which std reports a
/// symlink). Other reparse points are no links: the folders and placeholder files of a cloud
/// drive (OneDrive) carry one, and the remote folder may well be inside such a drive.
fn is_link_meta(m: &std::fs::Metadata) -> bool {
    m.file_type().is_symlink()
}

fn local_time(t: std::time::SystemTime) -> Option<DateTime> {
    let t = jiff::Timestamp::try_from(t).ok()?;
    Some(t.to_zoned_datetime(jiff::tz::TimeZone::system()).datetime())
}

impl RemoteFs for DirFs {
    fn is_dir(&self, rel: &[String]) -> bool {
        self.path(rel).is_some_and(|p| p.is_dir())
    }

    fn is_link(&self, rel: &[String]) -> bool {
        self.path(rel)
            .and_then(|p| std::fs::symlink_metadata(p).ok())
            .is_some_and(|m| is_link_meta(&m))
    }

    fn list(&self, rel: &[String]) -> Option<Vec<FileEntry>> {
        let dir = self.path(rel)?;
        let mut out = Vec::new();
        for e in std::fs::read_dir(dir).ok()?.flatten() {
            let Ok(m) = std::fs::symlink_metadata(e.path()) else {
                continue;
            };
            out.push(FileEntry {
                name: e.file_name().to_string_lossy().into_owned(),
                is_dir: m.is_dir(),
                is_link: is_link_meta(&m),
                size: m.len(),
                modified: m.modified().ok().and_then(local_time),
            });
        }
        Some(out)
    }

    fn readable(&self, rel: &[String]) -> Option<PathBuf> {
        let p = self.path(rel)?;
        let m = std::fs::symlink_metadata(&p).ok()?;
        if !m.is_file() || is_link_meta(&m) {
            return None;
        }
        std::fs::File::open(&p).ok().map(|_| p)
    }

    fn delete(&mut self, rel: &[String]) -> bool {
        match self.path(rel) {
            Some(p) if !Path::new(&p).is_dir() => std::fs::remove_file(p).is_ok(),
            _ => false,
        }
    }
}

#[cfg(test)]
pub(crate) mod mem {
    //! An in-memory remote folder for the tests.
    use super::*;
    use std::collections::BTreeMap;

    #[derive(Clone, Debug, Default)]
    pub struct MemFs {
        /// Path (components joined with '/') -> entry; folders have `is_dir`.
        pub entries: BTreeMap<String, FileEntry>,
    }

    impl MemFs {
        pub fn add(&mut self, path: &str, is_dir: bool, size: u64) {
            self.add_entry(path, is_dir, false, size);
        }

        pub fn add_link(&mut self, path: &str) {
            self.add_entry(path, true, true, 0);
        }

        fn add_entry(&mut self, path: &str, is_dir: bool, is_link: bool, size: u64) {
            let name = path.rsplit('/').next().unwrap().to_string();
            let modified = Some(jiff::civil::date(2026, 12, 7).at(14, 5, 0, 0));
            self.entries
                .insert(path.to_string(), FileEntry { name, is_dir, is_link, size, modified });
        }

        fn get(&self, rel: &[String]) -> Option<&FileEntry> {
            self.entries.get(&rel.join("/"))
        }
    }

    impl RemoteFs for MemFs {
        fn is_dir(&self, rel: &[String]) -> bool {
            rel.is_empty() || self.get(rel).is_some_and(|e| e.is_dir)
        }

        fn is_link(&self, rel: &[String]) -> bool {
            self.get(rel).is_some_and(|e| e.is_link)
        }

        fn list(&self, rel: &[String]) -> Option<Vec<FileEntry>> {
            if !self.is_dir(rel) {
                return None;
            }
            let prefix = if rel.is_empty() { String::new() } else { rel.join("/") + "/" };
            Some(
                self.entries
                    .iter()
                    .filter(|(k, _)| k.starts_with(&prefix) && !k[prefix.len()..].contains('/'))
                    .map(|(_, e)| e.clone())
                    .collect(),
            )
        }

        fn readable(&self, rel: &[String]) -> Option<PathBuf> {
            let e = self.get(rel)?;
            (!e.is_dir && !e.is_link).then(|| PathBuf::from("/remote").join(rel.join("/")))
        }

        fn delete(&mut self, rel: &[String]) -> bool {
            match self.get(rel) {
                Some(e) if !e.is_dir => self.entries.remove(&rel.join("/")).is_some(),
                _ => false,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::mem::MemFs;
    use super::*;

    fn v(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn resolves_inside_only() {
        assert_eq!(resolve(&[], "a/b\\c"), Some(v(&["a", "b", "c"])));
        assert_eq!(resolve(&v(&["a"]), "../b"), Some(v(&["b"])));
        assert_eq!(resolve(&v(&["a"]), "\\\\b"), Some(v(&["a", "b"])));
        assert_eq!(resolve(&[], ".."), None);
        assert_eq!(resolve(&v(&["a"]), "../.."), None);
        assert_eq!(resolve(&[], "a/../../x"), None);
        assert_eq!(resolve(&[], "..."), None);
        assert_eq!(resolve(&[], ".. "), None);
        assert_eq!(resolve(&[], "C:\\Windows"), None);
        assert_eq!(resolve(&[], "file.txt:stream"), None);
        assert_eq!(resolve(&[], "a\u{0}b"), None);
    }

    #[test]
    fn wildcards() {
        assert!(wildcard_match("*.TXT", "readme.txt"));
        assert!(wildcard_match("*.*", "README"));
        assert!(wildcard_match("r?a*", "README"));
        assert!(!wildcard_match("*.bin", "readme.txt"));
        assert!(wildcard_match("*", ""));
        assert!(wildcard_match("a*b*c", "aXXbYYc"));
        assert!(!wildcard_match("a*b*c", "aXXbYY"));
    }

    #[test]
    fn found_files_are_sorted_by_name_without_case() {
        let mut fs = MemFs::default();
        for name in ["c.txt", "B.txt", "a.txt", "Zeta", "alpha"] {
            fs.add(name, false, 1);
        }
        let f = find_remote_files(&fs, &[], "").unwrap();
        let names: Vec<&str> = f.files.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["a.txt", "alpha", "B.txt", "c.txt", "Zeta"]);
    }

    #[test]
    fn find_skips_links_and_outside() {
        let mut fs = MemFs::default();
        fs.add("a.txt", false, 10);
        fs.add("sub", true, 0);
        fs.add("sub/b.txt", false, 5);
        fs.add_link("link");
        fs.add("link/secret", false, 1);
        let f = find_remote_files(&fs, &[], "").unwrap();
        assert_eq!(f.files.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["a.txt", "sub"]);
        let f = find_remote_files(&fs, &[], "sub/*.txt").unwrap();
        assert_eq!(f.folder, v(&["sub"]));
        assert_eq!(f.files.len(), 1);
        let denied = |wd: &[String], path: &str| find_remote_files(&fs, wd, path).unwrap_err().path;
        assert_eq!(denied(&[], "link"), "link");
        assert_eq!(denied(&[], "link/*"), "link\\*");
        assert_eq!(denied(&[], "../*"), "..\\*");
        assert_eq!(denied(&v(&["sub"]), "../../x"), "sub\\..\\..\\x");
    }

    #[test]
    fn dir_fs_on_disk() {
        let root = std::env::temp_dir().join(format!("paxon-remote-fs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::write(root.join("sub").join("x.txt"), b"hello").unwrap();
        let mut fs = DirFs::new(&root);
        assert!(fs.is_dir(&v(&["sub"])));
        let list = fs.list(&v(&["sub"])).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].size, 5);
        assert!(fs.readable(&v(&["sub", "x.txt"])).is_some());
        assert!(fs.readable(&v(&["..", "x.txt"])).is_none());
        assert!(!fs.delete(&v(&["sub"])));
        assert!(fs.delete(&v(&["sub", "x.txt"])));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A link to a folder inside `root`: a symbolic link, on Windows a junction (which needs
    /// no privilege). False if the system cannot make one.
    fn make_dir_link(target: &Path, link: &Path) -> bool {
        #[cfg(windows)]
        {
            std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(link)
                .arg(target)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(target, link).is_ok()
        }
        #[cfg(not(any(windows, unix)))]
        {
            let _ = (target, link);
            false
        }
    }

    /// TR-8: only links count as links (a junction does, a plain folder or file does not);
    /// they are neither listed by `find_remote_files` nor followed.
    #[test]
    fn dir_fs_links_on_disk() {
        let base = std::env::temp_dir().join(format!("paxon-remote-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("root");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::create_dir_all(base.join("outside")).unwrap();
        std::fs::write(base.join("outside").join("secret.txt"), b"x").unwrap();
        std::fs::write(root.join("a.txt"), b"hello").unwrap();
        let fs = DirFs::new(&root);
        assert!(!fs.is_link(&v(&["sub"])));
        assert!(!fs.is_link(&v(&["a.txt"])));
        if make_dir_link(&base.join("outside"), &root.join("jump")) {
            assert!(fs.is_link(&v(&["jump"])));
            let list = fs.list(&[]).unwrap();
            assert!(list.iter().any(|e| e.name == "jump" && e.is_link));
            assert!(list.iter().any(|e| e.name == "sub" && !e.is_link));
            let found = find_remote_files(&fs, &[], "").unwrap();
            let mut names: Vec<&str> = found.files.iter().map(|e| e.name.as_str()).collect();
            names.sort();
            assert_eq!(names, ["a.txt", "sub"]);
            assert!(find_remote_files(&fs, &[], "jump/*").is_err());
            // removes the link, not what it points to
            let _ = std::fs::remove_dir(root.join("jump"));
            let _ = std::fs::remove_file(root.join("jump"));
        }
        assert!(base.join("outside").join("secret.txt").exists());
        let _ = std::fs::remove_dir_all(&base);
    }
}
