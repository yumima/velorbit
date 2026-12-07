//! Waiting for a route the rider exports in their browser (R324): the route file that lands in
//! their Downloads folder after they asked, taken once its download has finished.
//!
//! Browsers finish a download differently: Chrome and Edge write `<name>.crdownload` and rename
//! it, Firefox writes the file empty with a `<name>.part` beside it, Safari fills a
//! `<name>.download` folder, and some write straight to the final name. So a file counts once
//! it has a route file's extension, is not empty, has no `.part` beside it, and its size and
//! modification time held between two looks. A file is new if it was not there when the wait
//! began, or has changed since: a route exported again under an old name counts.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use orqwa_routes::route_file::ROUTE_EXTENSIONS;

/// What a file looked like: its size and when it was last written.
type Stamp = (u64, Option<SystemTime>);

/// A route file whose download has finished.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arrival {
    /// A route, ready to import.
    Route(PathBuf),
    /// A file with a route file's name that holds no route Velorbit can read. It is looked at
    /// again if it changes.
    Unreadable(PathBuf),
}

/// A wait for a new route file in a folder, looked at every so often with [`Self::poll`].
#[derive(Debug)]
pub struct DownloadWatch {
    dir: PathBuf,
    /// The files and how they looked when the wait began, and each file since given out as it
    /// was then; `None` until the folder could first be read.
    seen: Option<HashMap<PathBuf, Stamp>>,
    /// New files and how they looked at the last look, until one holds.
    settling: HashMap<PathBuf, Stamp>,
}

impl DownloadWatch {
    /// Starts waiting for a route file in `dir`; what is there already does not count.
    #[must_use]
    pub fn new(dir: &Path) -> Self {
        let mut watch = Self {
            dir: dir.to_owned(),
            seen: None,
            settling: HashMap::new(),
        };
        watch.seen = watch.files();
        watch
    }

    /// The folder waited on.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// A route file whose download has finished since the wait began, if one has. Each file is
    /// given out once as it is; it comes again only if it changes.
    pub fn poll(&mut self) -> Option<Arrival> {
        let now = self.files()?;
        // What is there when the folder can first be read (after a permission prompt, say)
        // still counts as there before.
        let Some(seen) = self.seen.as_mut() else {
            self.seen = Some(now);
            return None;
        };
        let new: HashMap<PathBuf, Stamp> = now
            .into_iter()
            .filter(|(path, stamp)| {
                seen.get(path) != Some(stamp)
                    && stamp.0 > 0
                    && is_route_file(path)
                    && !in_progress(path)
            })
            .collect();
        let settled = new
            .iter()
            .filter(|(path, stamp)| self.settling.get(*path) == Some(stamp))
            .map(|(path, _)| path.clone())
            .min();
        self.settling = new;
        let path = settled?;
        let stamp = self.settling.remove(&path)?;
        seen.insert(path.clone(), stamp);
        let readable = std::fs::read(&path)
            .is_ok_and(|bytes| orqwa_routes::route_file::to_gpx(&bytes).is_ok());
        Some(if readable {
            Arrival::Route(path)
        } else {
            Arrival::Unreadable(path)
        })
    }

    /// The files in the folder with how they look; `None` if it cannot be read.
    fn files(&self) -> Option<HashMap<PathBuf, Stamp>> {
        let entries = std::fs::read_dir(&self.dir).ok()?;
        Some(
            entries
                .flatten()
                .filter_map(|entry| {
                    let meta = entry.metadata().ok()?;
                    meta.is_file()
                        .then(|| (entry.path(), (meta.len(), meta.modified().ok())))
                })
                .collect(),
        )
    }
}

fn is_route_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| ROUTE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// Firefox's download still running: the file with a `.part` beside it.
fn in_progress(path: &Path) -> bool {
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    Path::new(&part).exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROUTE: &str = "<gpx><trk><trkseg><trkpt lat=\"1\" lon=\"2\"/></trkseg></trk></gpx>";

    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("velorbit-downloads-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn route(dir: &Path, name: &str) -> Arrival {
        Arrival::Route(dir.join(name))
    }

    #[test]
    fn a_route_is_taken_once_its_download_has_settled() {
        let dir = folder("settled");
        let mut watch = DownloadWatch::new(&dir);
        std::fs::write(dir.join("Hawk Hill.gpx"), ROUTE).unwrap();

        assert_eq!(watch.poll(), None, "just written: it may still grow");
        assert_eq!(watch.poll(), Some(route(&dir, "Hawk Hill.gpx")));
        assert_eq!(watch.poll(), None, "given once");
        assert_eq!(watch.poll(), None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn files_there_before_the_rider_asked_do_not_count() {
        let dir = folder("before");
        std::fs::write(dir.join("old.gpx"), ROUTE).unwrap();
        let mut watch = DownloadWatch::new(&dir);

        assert_eq!(watch.poll(), None);
        assert_eq!(watch.poll(), None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_route_exported_again_under_an_old_name_counts() {
        let dir = folder("again");
        std::fs::write(dir.join("Hawk Hill.gpx"), &ROUTE[..30]).unwrap();
        let mut watch = DownloadWatch::new(&dir);
        std::fs::write(dir.join("Hawk Hill.gpx"), ROUTE).unwrap();
        watch.poll();

        assert_eq!(watch.poll(), Some(route(&dir, "Hawk Hill.gpx")));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_folder_that_cannot_be_read_at_first_still_ignores_what_was_there() {
        let parent = folder("unreadable");
        let dir = parent.join("Downloads");
        let mut watch = DownloadWatch::new(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("old.gpx"), ROUTE).unwrap();

        for _ in 0..3 {
            assert_eq!(
                watch.poll(),
                None,
                "there when the folder could first be read"
            );
        }
        std::fs::write(dir.join("new.gpx"), ROUTE).unwrap();
        watch.poll();
        assert_eq!(watch.poll(), Some(route(&dir, "new.gpx")));
        std::fs::remove_dir_all(parent).unwrap();
    }

    #[test]
    fn downloads_still_running_wait() {
        let dir = folder("running");
        let mut watch = DownloadWatch::new(&dir);
        // Chrome's, under its own name until done; Firefox's, beside a .part file.
        std::fs::write(dir.join("a.gpx.crdownload"), ROUTE).unwrap();
        std::fs::write(dir.join("b.gpx"), "").unwrap();
        std::fs::write(dir.join("b.gpx.part"), "x").unwrap();
        for _ in 0..3 {
            assert_eq!(watch.poll(), None);
        }

        std::fs::remove_file(dir.join("b.gpx.part")).unwrap();
        std::fs::write(dir.join("b.gpx"), ROUTE).unwrap();
        watch.poll();

        assert_eq!(watch.poll(), Some(route(&dir, "b.gpx")));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_growing_file_waits_until_it_holds() {
        let dir = folder("growing");
        let mut watch = DownloadWatch::new(&dir);
        std::fs::write(dir.join("r.gpx"), &ROUTE[..20]).unwrap();
        watch.poll();
        std::fs::write(dir.join("r.gpx"), ROUTE).unwrap();

        assert_eq!(watch.poll(), None, "it grew since the last look");
        assert_eq!(watch.poll(), Some(route(&dir, "r.gpx")));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_file_that_is_no_route_is_told_once_and_looked_at_again_when_it_changes() {
        let dir = folder("unreadable-file");
        let mut watch = DownloadWatch::new(&dir);
        std::fs::write(dir.join("photo.jpg"), "jpeg").unwrap();
        std::fs::write(dir.join("r.gpx"), "<gpx><trk><trkseg>").unwrap();
        watch.poll();

        assert_eq!(
            watch.poll(),
            Some(Arrival::Unreadable(dir.join("r.gpx"))),
            "a stalled download, written under its final name"
        );
        assert_eq!(watch.poll(), None, "told once");
        std::fs::write(dir.join("r.gpx"), ROUTE).unwrap();
        watch.poll();
        assert_eq!(
            watch.poll(),
            Some(route(&dir, "r.gpx")),
            "finished after all"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn extensions_count_in_any_case() {
        let dir = folder("case");
        let mut watch = DownloadWatch::new(&dir);
        std::fs::write(dir.join("Route.GPX"), ROUTE).unwrap();
        watch.poll();

        assert_eq!(watch.poll(), Some(route(&dir, "Route.GPX")));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
