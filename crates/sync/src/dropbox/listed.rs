//! What a listing says is there, once all its pages are read.
//!
//! A listing is read while others write, so a path can come again: with another revision, or
//! as deleted. Dropbox's documentation of `list_folder` says how to follow it: take the
//! entries in order, and let each one replace what is known at its path.

use std::collections::BTreeMap;

use super::api::Entry;

/// The entries of a listing by lowercase path, each path once.
#[derive(Default)]
pub(super) struct Listed(BTreeMap<String, Entry>);

impl Listed {
    /// Takes the next entries, in the order they were listed. One without a path cannot be
    /// placed, and is left out.
    pub(super) fn follow(&mut self, entries: Vec<Entry>) {
        for entry in entries {
            let Some(path) = entry.path_lower.clone() else {
                continue;
            };
            if entry.tag != "folder" {
                self.forget_inside(&path);
            }
            if entry.tag == "deleted" {
                self.0.remove(&path);
            } else {
                self.0.insert(path, entry);
            }
        }
    }

    /// Drops what is known inside the folder `path`: something else is there now.
    fn forget_inside(&mut self, path: &str) {
        let inside = format!("{path}/");
        let known = self.0.range(inside.clone()..);
        let gone: Vec<String> = known
            .map(|(other, _)| other)
            .take_while(|other| other.starts_with(&inside))
            .cloned()
            .collect();
        for other in gone {
            self.0.remove(&other);
        }
    }

    /// What is there, in the order of the paths.
    pub(super) fn into_entries(self) -> Vec<Entry> {
        self.0.into_values().collect()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::Listed;

    /// The files left after following `entries`: tag, path and revision (`""`: none).
    fn left(entries: &[(&str, &str, &str)]) -> Vec<(String, String)> {
        let mut listed = Listed::default();
        for (tag, path, rev) in entries {
            let mut entry = json!({".tag": tag, "path_lower": path});
            if !rev.is_empty() {
                entry["rev"] = json!(rev);
            }
            listed.follow(vec![serde_json::from_value(entry).unwrap()]);
        }
        let files = super::super::api::files(listed.into_entries());
        files.into_iter().map(|it| (it.path, it.rev)).collect()
    }

    fn file(path: &str, rev: &str) -> (String, String) {
        (path.to_owned(), rev.to_owned())
    }

    #[test]
    fn a_folder_listed_again_keeps_what_it_holds() {
        let again = [("file", "/a/x", "1"), ("folder", "/a", "")];
        assert_eq!(left(&again), [file("a/x", "1")]);
    }

    #[test]
    fn a_deleted_folder_takes_only_what_was_inside() {
        let entries = [
            ("file", "/a/x", "1"),
            ("file", "/a/b/y", "1"),
            ("file", "/a b/z", "1"),
            ("file", "/ab", "1"),
            ("deleted", "/a", ""),
        ];
        assert_eq!(left(&entries), [file("a b/z", "1"), file("ab", "1")]);
    }

    #[test]
    fn a_later_entry_without_a_revision_makes_the_file_unreadable_not_missing() {
        let entries = [("file", "/x", "1"), ("file", "/x", "")];
        assert_eq!(left(&entries), [file("x", "")]);
    }
}
