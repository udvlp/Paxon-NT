//! A tree of files in memory.

use std::collections::BTreeMap;
use std::io::{Error, ErrorKind, Result};
use std::path::{Component, Path, PathBuf};

use crate::time::SystemTime;

/// A file or a folder (None: no data).
#[derive(Clone, Debug)]
pub struct Entry {
    pub data: Option<Vec<u8>>,
    pub modified: SystemTime,
}

/// The files and folders by their path; the folders above one are there without an entry.
#[derive(Debug, Default)]
pub struct Tree(BTreeMap<PathBuf, Entry>);

/// `path` from the root, without `.` and `..`.
pub fn plain(path: &Path) -> PathBuf {
    let mut out = PathBuf::from("/");
    for c in path.components() {
        match c {
            Component::Normal(n) => out.push(n),
            Component::ParentDir => {
                out.pop();
            }
            _ => {}
        }
    }
    out
}

impl Tree {
    pub fn get(&self, path: &Path) -> Option<&Entry> {
        self.0.get(&plain(path))
    }

    pub fn is_file(&self, path: &Path) -> bool {
        self.get(path).is_some_and(|e| e.data.is_some())
    }

    pub fn is_dir(&self, path: &Path) -> bool {
        let p = plain(path);
        match self.0.get(&p) {
            Some(e) => e.data.is_none(),
            None => p == Path::new("/") || self.below(&p).next().is_some(),
        }
    }

    /// What lies below the folder `dir`, at any depth.
    fn below<'a>(&'a self, dir: &'a Path) -> impl Iterator<Item = &'a PathBuf> {
        self.0
            .range(dir.to_path_buf()..)
            .map(|(p, _)| p)
            .filter(move |p| p.as_path() != dir && p.starts_with(dir))
    }

    pub fn read(&self, path: &Path) -> Result<&Vec<u8>> {
        match self.get(path) {
            Some(Entry { data: Some(d), .. }) => Ok(d),
            Some(_) => Err(ErrorKind::IsADirectory.into()),
            None if self.is_dir(path) => Err(ErrorKind::IsADirectory.into()),
            None => Err(ErrorKind::NotFound.into()),
        }
    }

    /// The file at `path` with `data` in place of what it had; its folder has to be there.
    pub fn write(&mut self, path: &Path, data: Vec<u8>, now: SystemTime) -> Result<()> {
        if self.is_dir(path) {
            return Err(ErrorKind::IsADirectory.into());
        }
        let p = plain(path);
        if !p.parent().is_some_and(|d| self.is_dir(d)) {
            return Err(ErrorKind::NotFound.into());
        }
        self.0.insert(p, Entry { data: Some(data), modified: now });
        Ok(())
    }

    /// The data of the file at `path`, to be changed.
    pub fn data_mut(&mut self, path: &Path, now: SystemTime) -> Result<&mut Vec<u8>> {
        let e = self.0.get_mut(&plain(path)).ok_or(ErrorKind::NotFound)?;
        e.modified = now;
        e.data.as_mut().ok_or(Error::from(ErrorKind::IsADirectory))
    }

    pub fn create_dir_all(&mut self, path: &Path, now: SystemTime) -> Result<()> {
        let p = plain(path);
        if p.ancestors().any(|a| self.is_file(a)) {
            return Err(ErrorKind::NotADirectory.into());
        }
        self.0.entry(p).or_insert(Entry { data: None, modified: now });
        Ok(())
    }

    pub fn create_dir(&mut self, path: &Path, now: SystemTime) -> Result<()> {
        let p = plain(path);
        if self.is_dir(&p) || self.is_file(&p) {
            return Err(ErrorKind::AlreadyExists.into());
        }
        if !p.parent().is_some_and(|d| self.is_dir(d)) {
            return Err(ErrorKind::NotFound.into());
        }
        self.create_dir_all(&p, now)
    }

    /// Takes the file at `path` away.
    pub fn remove_file(&mut self, path: &Path) -> Result<()> {
        if !self.is_file(path) {
            let there = self.is_dir(path);
            return Err(if there { ErrorKind::IsADirectory } else { ErrorKind::NotFound }.into());
        }
        self.keep_folder(path);
        self.0.remove(&plain(path));
        Ok(())
    }

    /// The folder of `path` stays when what is in it goes.
    fn keep_folder(&mut self, path: &Path) {
        let p = plain(path);
        if let (Some(dir), Some(e)) = (p.parent(), self.0.get(&p)) {
            let modified = e.modified;
            self.0.entry(dir.to_path_buf()).or_insert(Entry { data: None, modified });
        }
    }

    pub fn remove_dir(&mut self, path: &Path) -> Result<()> {
        let p = plain(path);
        if !self.is_dir(&p) {
            return Err(ErrorKind::NotFound.into());
        }
        if self.below(&p).next().is_some() {
            return Err(ErrorKind::DirectoryNotEmpty.into());
        }
        self.keep_folder(&p);
        self.0.remove(&p);
        Ok(())
    }

    /// Takes the folder at `path` with all in it away; the files that went.
    pub fn remove_dir_all(&mut self, path: &Path) -> Result<Vec<PathBuf>> {
        let p = plain(path);
        if !self.is_dir(&p) {
            return Err(ErrorKind::NotFound.into());
        }
        let gone: Vec<PathBuf> = self.below(&p).cloned().collect();
        for g in &gone {
            self.0.remove(g);
        }
        self.keep_folder(&p);
        self.0.remove(&p);
        Ok(gone)
    }

    /// Moves a file, over one that is there.
    pub fn rename(&mut self, from: &Path, to: &Path) -> Result<()> {
        let e = self.get(from).cloned().ok_or(ErrorKind::NotFound)?;
        let data = e.data.ok_or(ErrorKind::IsADirectory)?;
        self.write(to, data, e.modified)?;
        if plain(from) != plain(to) {
            self.remove_file(from)?;
        }
        Ok(())
    }

    /// The names in the folder `path`, in order.
    pub fn read_dir(&self, path: &Path) -> Result<Vec<PathBuf>> {
        let p = plain(path);
        if !self.is_dir(&p) {
            return Err(ErrorKind::NotFound.into());
        }
        let mut names: Vec<PathBuf> = Vec::new();
        for below in self.below(&p) {
            let rest = below.strip_prefix(&p).unwrap_or(below);
            let Some(Component::Normal(first)) = rest.components().next() else { continue };
            let child = p.join(first);
            if names.last() != Some(&child) {
                names.push(child);
            }
        }
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> SystemTime {
        SystemTime::now()
    }

    #[test]
    fn files_are_written_moved_and_removed() {
        let mut t = Tree::default();
        let p = Path::new;
        // (no folder, no file)
        assert!(t.write(p("/a/b.txt"), vec![1], now()).is_err());
        t.create_dir_all(p("/a/c"), now()).unwrap();
        t.write(p("/a/b.txt"), vec![1], now()).unwrap();
        assert!(t.is_file(p("/a/./c/../b.txt")) && t.is_dir(p("/a")) && !t.is_dir(p("/x")));
        assert_eq!(t.read(p("/a/b.txt")).unwrap(), &vec![1]);
        t.data_mut(p("/a/b.txt"), now()).unwrap().push(2);
        t.rename(p("/a/b.txt"), p("/a/c/d.txt")).unwrap();
        assert!(!t.is_file(p("/a/b.txt")));
        assert_eq!(t.read(p("/a/c/d.txt")).unwrap(), &vec![1, 2]);
        assert_eq!(t.read(p("/a/b.txt")).unwrap_err().kind(), ErrorKind::NotFound);
        assert_eq!(t.read(p("/a/c")).unwrap_err().kind(), ErrorKind::IsADirectory);
        assert!(t.remove_dir(p("/a/c")).is_err());
        t.remove_file(p("/a/c/d.txt")).unwrap();
        assert!(t.is_dir(p("/a/c")));
        t.remove_dir(p("/a/c")).unwrap();
        t.create_dir(p("/a/e"), now()).unwrap();
        assert!(t.create_dir(p("/a/e"), now()).is_err() && t.create_dir(p("/x/e"), now()).is_err());
        assert!(t.is_dir(p("/a")) && !t.is_dir(p("/a/c")));
    }

    #[test]
    fn a_folder_lists_each_name_once() {
        let mut t = Tree::default();
        let p = Path::new;
        for d in ["/r/b", "/r/a/x", "/r/a/y", "/rest"] {
            t.create_dir_all(p(d), now()).unwrap();
        }
        t.write(p("/r/a.txt"), vec![], now()).unwrap();
        let names = t.read_dir(p("/r")).unwrap();
        let mut names: Vec<_> = names.iter().map(|n| n.display().to_string()).collect();
        for n in &mut names {
            *n = n.replace('\\', "/");
        }
        names.sort();
        assert_eq!(names, ["/r/a", "/r/a.txt", "/r/b"]);
        assert_eq!(t.remove_dir_all(p("/r")).unwrap().len(), 4);
        assert!(!t.is_dir(p("/r")) && t.is_dir(p("/rest")));
    }
}
