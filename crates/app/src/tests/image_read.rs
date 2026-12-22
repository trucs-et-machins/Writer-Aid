//! Reading a picked file: what is refused, and the 25 MiB limit at the byte, on temporary files.

use std::fs::File;
use std::io::{self, Cursor};
use std::path::Path;

use wa_api::PictureRefusal;

use crate::images::MAX_INPUT_BYTES;
use crate::shell::pick_image::read::{buffer, from_file, from_path, read_capped, read_into};

/// The start of a PNG file, then filler up to `len` bytes.
fn png_of(len: usize) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.resize(len, 0x2E);
    bytes
}

/// Writes `bytes` as `name` in `dir` and returns its path.
fn write(dir: &Path, name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let path = dir.join(name);
    wa_vault::fsx::write_atomic(&path, bytes).expect("written");
    path
}

#[test]
fn the_buffer_is_reserved_once_and_a_read_never_moves_it() {
    let mut bytes = buffer();
    assert_eq!(
        bytes.capacity(),
        MAX_INPUT_BYTES + 1,
        "reserved at the limit"
    );
    let (pointer, capacity) = (bytes.as_ptr(), bytes.capacity());
    read_into(&mut bytes, Cursor::new(png_of(1024 * 1024)), 0).expect("read");
    assert_eq!(bytes.len(), 1024 * 1024);
    assert_eq!(bytes.as_ptr(), pointer, "no reallocation");
    assert_eq!(bytes.capacity(), capacity, "same capacity");
}

#[test]
fn a_small_picture_is_read_whole() {
    let dir = tempfile::tempdir().expect("folder");
    let bytes = png_of(64);
    let path = write(dir.path(), "a.png", &bytes);
    assert_eq!(from_path(&path).expect("read").as_slice(), bytes.as_slice());
    let file = File::open(&path).expect("opened");
    assert_eq!(from_file(file).expect("read").as_slice(), bytes.as_slice());
}

#[test]
fn exactly_25_mib_is_read_and_one_byte_more_is_refused() {
    let dir = tempfile::tempdir().expect("folder");
    let exact = write(dir.path(), "exact.png", &png_of(MAX_INPUT_BYTES));
    assert_eq!(from_path(&exact).expect("read").len(), MAX_INPUT_BYTES);
    let over = write(dir.path(), "over.png", &png_of(MAX_INPUT_BYTES + 1));
    assert_eq!(from_path(&over), Err(PictureRefusal::TooBig));
}

#[test]
fn a_reader_over_the_limit_is_refused_while_it_is_read() {
    let refused = read_capped(io::repeat(0x89), 0);
    assert_eq!(
        refused.map(|bytes| bytes.len()),
        Err(PictureRefusal::TooBig)
    );
}

/// A reader that counts the bytes pulled from it.
struct Counting<R> {
    inner: R,
    pulled: usize,
}

impl<R: io::Read> io::Read for Counting<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let read = self.inner.read(buf)?;
        self.pulled += read;
        Ok(read)
    }
}

#[test]
fn no_more_than_one_byte_past_the_limit_is_ever_pulled() {
    let mut source = Counting {
        inner: io::Read::take(
            io::repeat(0),
            2 * u64::try_from(MAX_INPUT_BYTES).unwrap_or(0),
        ),
        pulled: 0,
    };
    let refused = read_capped(&mut source, 0);
    assert_eq!(
        refused.map(|bytes| bytes.len()),
        Err(PictureRefusal::TooBig)
    );
    assert_eq!(
        source.pulled,
        MAX_INPUT_BYTES + 1,
        "the read stops at the limit"
    );
}

#[test]
fn a_file_whose_length_changes_while_read_is_refused() {
    let grown = read_capped(Cursor::new(png_of(30)), 10);
    assert_eq!(
        grown.map(|bytes| bytes.len()),
        Err(PictureRefusal::Unreadable)
    );
    let same = read_capped(Cursor::new(png_of(30)), 30);
    assert_eq!(same.map(|bytes| bytes.len()), Ok(30));
    let unknown = read_capped(Cursor::new(png_of(30)), 0);
    assert_eq!(unknown.map(|bytes| bytes.len()), Ok(30));
}

#[test]
fn a_folder_is_refused_as_unreadable() {
    let dir = tempfile::tempdir().expect("folder");
    assert_eq!(from_path(dir.path()), Err(PictureRefusal::Unreadable));
}

#[test]
fn a_missing_file_is_unreadable_and_its_name_stays_out_of_the_answer() {
    let dir = tempfile::tempdir().expect("folder");
    let refused = from_path(&dir.path().join("secret-name.png"));
    let text = format!("{refused:?}");
    assert_eq!(refused.map(|_bytes| ()), Err(PictureRefusal::Unreadable));
    assert!(!text.contains("secret-name"), "no file name in the answer");
    let folder = dir.path().to_string_lossy().into_owned();
    assert!(!text.contains(&folder), "no folder in the answer");
}

#[test]
fn text_and_markup_are_refused_by_their_kind() {
    let dir = tempfile::tempdir().expect("folder");
    let text = write(dir.path(), "a.txt", b"not a picture at all");
    assert_eq!(from_path(&text), Err(PictureRefusal::NotAPicture));
    let empty = write(dir.path(), "empty.png", b"");
    assert_eq!(from_path(&empty), Err(PictureRefusal::NotAPicture));
    let markup = write(dir.path(), "b.png", b"  \n<svg xmlns=\"x\"/>");
    assert_eq!(from_path(&markup), Err(PictureRefusal::Svg));
}

#[test]
fn a_webp_signature_is_accepted_by_kind() {
    let dir = tempfile::tempdir().expect("folder");
    let mut bytes = b"RIFF\x10\0\0\0WEBP".to_vec();
    bytes.extend_from_slice(b"VP8L\x04\0\0\0\0\0\0\0");
    let path = write(dir.path(), "c.webp", &bytes);
    from_path(&path).expect("read");
}

#[cfg(unix)]
mod unix {
    use std::fs::File;
    use std::os::fd::OwnedFd;
    use std::process::Command;
    use std::time::{Duration, Instant};

    use wa_api::PictureRefusal;

    use crate::shell::pick_image::read::{from_file, from_path};

    /// A named pipe at `path`, made with the system's `mkfifo`.
    fn pipe(path: &std::path::Path) {
        let made = Command::new("mkfifo")
            .arg(path)
            .status()
            .expect("mkfifo runs");
        assert!(made.success(), "mkfifo made the pipe");
    }

    #[test]
    fn a_pipe_is_refused_at_once_and_never_waited_on() {
        let dir = tempfile::tempdir().expect("folder");
        let path = dir.path().join("pipe.png");
        pipe(&path);
        let started = Instant::now();
        assert_eq!(from_path(&path), Err(PictureRefusal::Unreadable));
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "no open of the pipe"
        );
    }

    #[test]
    fn an_open_pipe_is_refused_without_a_read() {
        let (reader, writer) = std::io::pipe().expect("pipe");
        drop(writer);
        let file = File::from(OwnedFd::from(reader));
        assert_eq!(
            from_file(file).map(|_bytes| ()),
            Err(PictureRefusal::Unreadable)
        );
    }
}
