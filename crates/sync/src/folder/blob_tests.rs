//! The folder remote refuses a blob longer than the largest envelope, before reading it.

use std::fs::{self, File};

use crate::{FolderRemote, Remote as _};

#[test]
fn a_blob_longer_than_the_largest_envelope_is_refused_before_it_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("vault");
    fs::create_dir_all(root.join("blobs")).unwrap();
    let path = "blobs/0123456789abcdefghjkmnpqrs.wa";
    let long = File::create(root.join(path)).unwrap();
    long.set_len(crate::layout::blob_limit() + 1).unwrap();
    let mut remote = FolderRemote::new(&root);
    let refused = remote.get(path);
    let message = refused.unwrap_err().to_string();
    assert!(
        message.starts_with("remote file cannot be downloaded") && message.contains(path),
        "refused as unreadable, not read: {message}"
    );
}
