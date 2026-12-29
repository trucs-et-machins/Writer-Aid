//! The files and folders the fake server holds.

use super::{Change, Server, Style};

/// One file.
#[derive(Debug, Clone)]
pub(super) struct Stored {
    pub(super) bytes: Vec<u8>,
    /// Its tag, strong and without quotes. It moves along with the file.
    pub(super) tag: String,
    /// When it was written, by the server's clock.
    pub(super) written: u64,
    /// The size a listing shows.
    pub(super) size: usize,
    /// When an upload over it was cut off, until the server notices.
    cut: Option<u64>,
}

/// A file, or a folder with all it holds, by path below it.
pub(super) struct Branch {
    files: Vec<(String, Stored)>,
    folders: Vec<String>,
}

/// The part of `path` below `top`: empty for `top` itself, else beginning with a slash.
pub(super) fn below<'a>(path: &'a str, top: &str) -> Option<&'a str> {
    if top.is_empty() {
        return Some(path);
    }
    path.strip_prefix(top)
        .filter(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// The folder `path` is in.
pub(super) fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// Whether a file or folder is there.
pub(super) fn exists(server: &Server, path: &str) -> bool {
    server.files.contains_key(path) || server.folders.contains(path)
}

/// Whether something above `path` is a file.
pub(super) fn inside_file(server: &Server, path: &str) -> bool {
    let mut above = path;
    while let Some((folder, _)) = above.rsplit_once('/') {
        if server.files.contains_key(folder) {
            return true;
        }
        above = folder;
    }
    false
}

/// Writes a file under a new tag, with the folders above it.
pub(super) fn store(server: &mut Server, path: &str, bytes: &[u8]) {
    server.writes += 1;
    let file = Stored {
        bytes: bytes.to_vec(),
        tag: tag(server, bytes.len()),
        written: server.now,
        size: bytes.len(),
        cut: None,
    };
    add_folders(server, parent(path));
    server.files.insert(path.to_owned(), file);
}

fn add_folders(server: &mut Server, path: &str) {
    let mut folder = path;
    while server.folders.insert(folder.to_owned()) && !folder.is_empty() {
        folder = parent(folder);
    }
}

/// Removes a file, or a folder with all it holds.
pub(super) fn remove(server: &mut Server, path: &str) {
    server.files.retain(|name, _| below(name, path).is_none());
    server.folders.retain(|name| below(name, path).is_none());
}

/// A copy of what is at `path`, tags included.
pub(super) fn branch(server: &Server, path: &str) -> Branch {
    let files = server.files.iter();
    let folders = server.folders.iter();
    Branch {
        files: files
            .filter_map(|(name, file)| Some((below(name, path)?.to_owned(), file.clone())))
            .collect(),
        folders: folders
            .filter_map(|name| Some(below(name, path)?.to_owned()))
            .collect(),
    }
}

/// Puts `branch` at `path`, in place of what is there.
pub(super) fn place(server: &mut Server, path: &str, branch: Branch) {
    remove(server, path);
    add_folders(server, parent(path));
    for folder in branch.folders {
        server.folders.insert(format!("{path}{folder}"));
    }
    for (name, file) in branch.files {
        server.files.insert(format!("{path}{name}"), file);
    }
}

/// What another device does.
pub(super) fn apply(server: &mut Server, change: Change) {
    match change {
        Change::Store(path, bytes) => store(server, &path, &bytes),
        Change::Remove(path) => remove(server, &path),
        Change::All(changes) => {
            for one in changes {
                apply(server, one);
            }
        },
    }
}

/// Nextcloud keeps whole blocks of 8 KiB of an upload cut off, in place of the old file. Its
/// listing shows the old tag and size until somebody downloads the file.
pub(super) fn cut(server: &mut Server, path: &str, sent: &[u8]) {
    let now = server.now;
    if let Some(file) = server.files.get_mut(path) {
        file.bytes = sent.as_chunks::<8192>().0.as_flattened().to_vec();
        file.cut = Some(now);
    }
}

/// What a download makes Nextcloud notice of an upload cut off: the size, and by a new tag
/// the change, unless it fell into the second in which the file was written.
pub(super) fn notice(server: &mut Server, path: &str) {
    server.writes += 1;
    let fresh = tag(server, 0);
    let Some(file) = server.files.get_mut(path) else {
        return;
    };
    let Some(cut) = file.cut.take() else {
        return;
    };
    file.size = file.bytes.len();
    if cut / 1000 != file.written / 1000 {
        file.tag = fresh;
        file.written = cut;
    }
}

/// A tag never given before.
fn tag(server: &Server, size: usize) -> String {
    if server.style == Style::Nextcloud {
        let spread = 0x9E37_79B9_7F4A_7C15_F39C_C060_5CED_C835_u128;
        return format!("{:032x}", u128::from(server.writes).wrapping_mul(spread));
    }
    format!("{size:x}-{:x}", server.now * 1000 + server.writes)
}
