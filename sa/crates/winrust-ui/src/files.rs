//! A file browser over a pluggable file system: the disk on the desktop, memory in the browser.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::UNIX_EPOCH;

use ely_gpui_component::{
    feedback::Alert,
    files::{FileExplorer, FileView},
    lists::DirEntry,
    primitives::Severity,
    theme::{ActiveTheme, TextSize},
};
use gpui::{
    App, Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div,
    prelude::*,
};
use jiff::Timestamp;

/// One entry a backend lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FsEntry {
    /// Its name, without a path.
    pub name: String,
    /// Whether it is a folder.
    pub is_dir: bool,
    /// Its size in bytes; zero for a folder.
    pub size: u64,
    /// When it changed, as milliseconds since the Unix epoch.
    pub modified_ms: Option<u64>,
}

impl FsEntry {
    /// The same entry in the shape Ely's file list takes.
    pub fn to_dir_entry(&self) -> DirEntry {
        let modified = self
            .modified_ms
            .and_then(|ms| Timestamp::from_millisecond(ms as i64).ok())
            .unwrap_or(Timestamp::UNIX_EPOCH);
        if self.is_dir {
            DirEntry::folder(self.name.clone(), modified)
        } else {
            DirEntry::file(self.name.clone(), self.size, modified)
        }
    }
}

/// Where a file browser reads folders from.
///
/// Implement it over the disk ([`DiskFs`]), over memory ([`MemoryFs`]) or over anything
/// else; a browser build plugs its own without touching the views.
pub trait FsBackend {
    /// The folder the browser may not climb above.
    fn root(&self) -> PathBuf;

    /// The entries of `dir`, folders first, then by name.
    fn read_dir(&self, dir: &Path) -> io::Result<Vec<FsEntry>>;
}

/// Sorts folders first, then names, ignoring case.
fn sorted(mut entries: Vec<FsEntry>) -> Vec<FsEntry> {
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    entries
}

/// The real file system, confined to one root folder.
pub struct DiskFs {
    root: PathBuf,
}

impl DiskFs {
    /// A backend rooted at `root`; the path is canonicalized when it exists.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        let root = std::fs::canonicalize(&root).unwrap_or(root);
        Self { root }
    }
}

impl FsBackend for DiskFs {
    fn root(&self) -> PathBuf {
        self.root.clone()
    }

    fn read_dir(&self, dir: &Path) -> io::Result<Vec<FsEntry>> {
        // The real path, so `..` or a link cannot climb out of the root.
        let dir = std::fs::canonicalize(dir)?;
        if !dir.starts_with(&self.root) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("{} is outside {}", dir.display(), self.root.display()),
            ));
        }
        let mut entries = Vec::new();
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let meta = entry.metadata().ok();
            entries.push(FsEntry {
                name: entry.file_name().to_string_lossy().into_owned(),
                is_dir: meta.as_ref().is_some_and(|m| m.is_dir()),
                size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
                modified_ms: meta
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as u64),
            });
        }
        Ok(sorted(entries))
    }
}

/// An in-memory tree, for the browser build, tests and demos.
pub struct MemoryFs {
    root: PathBuf,
    entries: BTreeMap<PathBuf, Vec<FsEntry>>,
}

impl MemoryFs {
    /// A small demo tree under `memory://winrust`.
    pub fn demo() -> Self {
        let root = PathBuf::from("memory://winrust");
        let entry = |name: &str, is_dir: bool, size: u64| FsEntry {
            name: name.to_string(),
            is_dir,
            size,
            modified_ms: Some(1_760_000_000_000),
        };
        let mut entries = BTreeMap::new();
        entries.insert(
            root.clone(),
            vec![
                entry("assets", true, 0),
                entry("src", true, 0),
                entry("README.md", false, 1_204),
                entry("winrust-sa.exe", false, 3_404_544),
            ],
        );
        entries.insert(
            root.join("assets"),
            vec![
                entry("icon.png", false, 8_192),
                entry("logo.svg", false, 3_110),
            ],
        );
        entries.insert(
            root.join("src"),
            vec![
                entry("app.rs", false, 12_880),
                entry("main.rs", false, 4_096),
                entry("overlay.rs", false, 6_912),
            ],
        );
        Self { root, entries }
    }
}

impl FsBackend for MemoryFs {
    fn root(&self) -> PathBuf {
        self.root.clone()
    }

    fn read_dir(&self, dir: &Path) -> io::Result<Vec<FsEntry>> {
        self.entries.get(dir).cloned().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, format!("{} is not a folder", dir.display()))
        })
    }
}

/// Runs with a file opened (a folder is opened by the browser itself).
pub type OnOpenFile = Rc<dyn Fn(&Path, &mut Window, &mut App)>;

/// A folder, browsable, confined to its backend's root.
pub struct FileBrowser {
    backend: Rc<dyn FsBackend>,
    path: Vec<SharedString>,
    levels: Vec<Vec<DirEntry>>,
    view: FileView,
    selected: Option<SharedString>,
    error: Option<SharedString>,
    on_open_file: Option<OnOpenFile>,
}

impl FileBrowser {
    /// A browser at its backend's root.
    pub fn new(backend: Rc<dyn FsBackend>) -> Self {
        let mut this = Self {
            backend,
            path: Vec::new(),
            levels: Vec::new(),
            view: FileView::List,
            selected: None,
            error: None,
            on_open_file: None,
        };
        let root = this.root_label();
        this.go_to(&[root]);
        this
    }

    /// Runs with each file opened; without it, a file click does nothing.
    pub fn on_open_file(
        mut self,
        handler: impl Fn(&Path, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_file = Some(Rc::new(handler));
        self
    }

    /// The folder shown, on disk.
    pub fn current_dir(&self) -> PathBuf {
        let mut dir = self.backend.root();
        for name in self.path.iter().skip(1) {
            dir.push(name.as_ref());
        }
        dir
    }

    fn root_label(&self) -> SharedString {
        let root = self.backend.root();
        root.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| root.display().to_string())
            .into()
    }

    /// Lists every folder from the root down to `path`, the root's first.
    fn go_to(&mut self, path: &[SharedString]) {
        if path.is_empty() {
            return;
        }
        let root = self.backend.root();
        let mut levels = Vec::with_capacity(path.len());
        let mut error = None;
        for depth in 0..path.len() {
            let mut dir = root.clone();
            for name in path.iter().skip(1).take(depth) {
                dir.push(name.as_ref());
            }
            match self.backend.read_dir(&dir) {
                Ok(entries) => levels.push(entries.iter().map(FsEntry::to_dir_entry).collect()),
                Err(problem) => {
                    error = Some(format!("{}: {problem}", dir.display()).into());
                    break;
                }
            }
        }
        if levels.len() == path.len() {
            self.path = path.to_vec();
            self.levels = levels;
            self.selected = None;
        }
        self.error = error;
    }
}

impl Render for FileBrowser {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let this = cx.entity();
        let view = self.view;
        let selected = self.selected.clone();
        let open_file = self.on_open_file.clone();
        let root = self.backend.root();
        let path = self.path.clone();
        let error = self.error.clone();

        let body = if path.is_empty() || self.levels.len() != path.len() {
            div()
                .p_4()
                .text_size(theme.text_size(TextSize::Base))
                .text_color(theme.colors.fg_muted)
                .child(error.clone().unwrap_or_else(|| "Reading the folder...".into()))
                .into_any_element()
        } else {
            let mut explorer =
                FileExplorer::new("file-browser", path.clone(), self.levels.clone(), view);
            if let Some(name) = selected {
                explorer = explorer.selected(name);
            }
            explorer
                .on_view({
                    let this = this.clone();
                    move |view, _, cx| {
                        this.update(cx, |browser, cx| {
                            browser.view = view;
                            cx.notify();
                        });
                    }
                })
                .on_navigate({
                    let this = this.clone();
                    move |path, _, cx| {
                        this.update(cx, |browser, cx| {
                            browser.go_to(path);
                            cx.notify();
                        });
                    }
                })
                .on_select({
                    let this = this.clone();
                    move |name, _, cx| {
                        this.update(cx, |browser, cx| {
                            browser.selected = Some(name.clone());
                            cx.notify();
                        });
                    }
                })
                .on_open({
                    let root = root.clone();
                    let path = path.clone();
                    move |entry, window, cx| {
                        let Some(open) = &open_file else {
                            return;
                        };
                        let mut file = root.clone();
                        for name in path.iter().skip(1) {
                            file.push(name.as_ref());
                        }
                        file.push(entry.name().to_string());
                        open(&file, window, cx);
                    }
                })
                .into_any_element()
        };

        div()
            .size_full()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .when_some(error, |column, message| {
                column.child(Alert::new("file-browser-error", Severity::Danger, "Could not read the folder").body(message))
            })
            .child(div().text_size(theme.text_size(TextSize::Xs)).text_color(theme.colors.fg_subtle).child(root.display().to_string()))
            .child(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_fs_stays_inside_its_root() {
        let base = std::env::temp_dir().join(format!("winrust-ui-{}", std::process::id()));
        let root = base.join("root");
        std::fs::create_dir_all(root.join("inside")).unwrap();
        std::fs::write(root.join("inside").join("file.txt"), b"hi").unwrap();
        let fs = DiskFs::new(&root);
        let root = fs.root();
        assert!(fs.read_dir(&root).is_ok());
        assert!(fs.read_dir(&root.join("inside")).is_ok());
        assert!(
            fs.read_dir(&root.join("..")).is_err(),
            "a parent path cannot leave the root"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn memory_fs_lists_its_demo_tree() {
        let fs = MemoryFs::demo();
        let root = fs.root();
        let entries = fs.read_dir(&root).unwrap();
        assert!(entries.iter().any(|entry| entry.name == "src" && entry.is_dir));
        assert!(
            fs.read_dir(&root.join("src"))
                .unwrap()
                .iter()
                .any(|entry| entry.name == "main.rs")
        );
        assert!(fs.read_dir(&root.join("missing")).is_err());
    }
}
