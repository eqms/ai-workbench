//! Reading files of an untrusted directory without blocking or running out of
//! memory.
//!
//! A cloned repository can contain `README.md -> /dev/zero`, and an unpacked
//! archive a FIFO or a file of many gigabytes. Reading one of those with
//! `fs::read` takes the whole workbench down, all PTY panes included.

use std::fmt;
use std::io::Read;
use std::path::Path;

/// Largest text file that is turned into a browser page or a PDF.
pub const MAX_DOCUMENT_BYTES: u64 = 20 * 1024 * 1024;

/// Why a file was not read.
#[derive(Debug, PartialEq)]
pub enum ReadRefusal {
    Directory,
    /// Device, FIFO or socket — reading would block or never end.
    NotRegular,
    /// Larger than this many bytes.
    TooLarge(u64),
    /// Missing, no permission, or not valid UTF-8 where text was asked for.
    Unreadable,
}

impl fmt::Display for ReadRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Directory => write!(f, "is a directory"),
            Self::NotRegular => write!(f, "is a device, FIFO or socket"),
            Self::TooLarge(max) => write!(f, "is larger than {} MB", max / (1024 * 1024)),
            Self::Unreadable => write!(f, "cannot be read"),
        }
    }
}

impl std::error::Error for ReadRefusal {}

/// Read a regular file of at most `max` bytes, without ever blocking.
///
/// The file is opened with `O_NONBLOCK` and checked via `fstat` on the open
/// handle, so a FIFO or device is rejected before a single byte is read, and
/// cannot be swapped in between a `stat` and the `open`. The read is capped
/// with `take()` as well, because some regular files (`/proc`) report a size
/// of 0.
pub fn read_regular(path: &Path, max: u64) -> Result<Vec<u8>, ReadRefusal> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK);
    }
    let file = match options.open(path) {
        Ok(file) => file,
        Err(_) if path.is_dir() => return Err(ReadRefusal::Directory),
        Err(_) => return Err(ReadRefusal::Unreadable),
    };
    let meta = file.metadata().map_err(|_| ReadRefusal::Unreadable)?;
    if meta.is_dir() {
        return Err(ReadRefusal::Directory);
    }
    if !meta.is_file() {
        return Err(ReadRefusal::NotRegular);
    }
    if meta.len() > max {
        return Err(ReadRefusal::TooLarge(max));
    }

    let mut bytes = Vec::new();
    file.take(max.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|_| ReadRefusal::Unreadable)?;
    if bytes.len() as u64 > max {
        return Err(ReadRefusal::TooLarge(max));
    }
    Ok(bytes)
}

/// [`read_regular`] for text; anything but valid UTF-8 is refused.
pub fn read_regular_text(path: &Path, max: u64) -> Result<String, ReadRefusal> {
    String::from_utf8(read_regular(path, max)?).map_err(|_| ReadRefusal::Unreadable)
}

/// The text of a document that is only displayed, never written back.
///
/// Bytes that are not UTF-8 become `U+FFFD`: a Latin-1 file is worth showing
/// with a few replacement characters. The error names the file, it ends up in
/// the footer as it is.
pub fn read_document_lossy(path: &Path) -> anyhow::Result<String> {
    let bytes = read_regular(path, MAX_DOCUMENT_BYTES).map_err(|e| {
        let name = path.file_name().unwrap_or(path.as_os_str());
        anyhow::anyhow!("{} {}", name.to_string_lossy(), e)
    })?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}
