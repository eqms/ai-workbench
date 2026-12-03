//! Image paste that arrives as text.
//!
//! When the workbench runs on a remote host, the image in the local clipboard
//! never reaches it: the terminal can only send bytes down the SSH PTY. What
//! does travel is text — iTerm2 offers "paste Base64-encoded content" for an
//! image in the clipboard, and any other terminal can paste the output of
//! `base64 < shot.png`. This module recognizes such a paste, decodes it and
//! writes the image to a file *on the host the workbench runs on*, so the
//! caller can hand the inner application a path that actually exists there.
//!
//! Recognition is deliberately strict — the whole paste must be Base64 and
//! the decoded bytes must start with a known image signature — so ordinary
//! text is never swallowed.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Upper bound for the decoded image. Screenshots are far below this; the
/// limit only keeps a runaway paste from filling the cache directory.
const MAX_IMAGE_BYTES: usize = 32 * 1024 * 1024;

/// Smallest paste worth inspecting: shorter than any real image.
const MIN_BASE64_LEN: usize = 64;

/// Pasted images older than this are removed when the next one is saved.
const KEEP_FOR: Duration = Duration::from_secs(7 * 24 * 60 * 60);

const FILE_PREFIX: &str = "pasted-image-";

static SEQUENCE: AtomicU32 = AtomicU32::new(0);

/// A decoded image paste.
#[derive(Debug, PartialEq, Eq)]
pub struct PastedImage {
    pub extension: &'static str,
    pub bytes: Vec<u8>,
}

/// File extension for the image signature at the start of `bytes`.
fn image_extension(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("gif")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

fn sextet(byte: u8) -> Option<u32> {
    match byte {
        b'A'..=b'Z' => Some(u32::from(byte - b'A')),
        b'a'..=b'z' => Some(u32::from(byte - b'a') + 26),
        b'0'..=b'9' => Some(u32::from(byte - b'0') + 52),
        b'+' | b'-' => Some(62),
        b'/' | b'_' => Some(63),
        _ => None,
    }
}

/// Decode standard or URL-safe Base64. ASCII whitespace is skipped (terminals
/// and `base64` wrap lines); padding is optional. Any other byte, data after
/// the padding or an impossible length yields `None`.
fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let mut acc: u32 = 0;
    let mut bits = 0u8;
    let mut symbols = 0usize;
    let mut padding = 0usize;
    for byte in text.bytes() {
        if byte.is_ascii_whitespace() {
            continue;
        }
        if byte == b'=' {
            padding += 1;
            continue;
        }
        if padding > 0 {
            return None;
        }
        acc = (acc << 6) | sextet(byte)?;
        bits += 6;
        symbols += 1;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    // One leftover symbol carries only 6 bits — not a whole byte.
    let valid_padding = match symbols % 4 {
        0 => padding == 0,
        2 => padding == 0 || padding == 2,
        3 => padding == 0 || padding == 1,
        _ => false,
    };
    // Leftover bits must be zero, otherwise the input was cut or is not Base64.
    (valid_padding && acc == 0).then_some(out)
}

/// Recognize a paste that is a Base64-encoded image, optionally wrapped as a
/// `data:image/…;base64,` URL. Returns `None` for anything else.
pub fn decode_image_paste(text: &str) -> Option<PastedImage> {
    let mut body = text.trim();
    if let Some(rest) = body.strip_prefix("data:image/") {
        // Only a real header (`png`, `svg+xml;charset=…`) may be dropped —
        // never a stretch of pasted text that merely precedes a data URL.
        let (header, data) = rest.split_once(";base64,")?;
        if header.len() > 64 || header.contains(|c: char| c.is_whitespace() || c == ',') {
            return None;
        }
        body = data.trim_start();
    }
    // Rough bound before decoding; the slack covers wrapped lines. The exact
    // limit is checked on the decoded bytes below.
    if body.len() < MIN_BASE64_LEN || body.len() / 4 * 3 > MAX_IMAGE_BYTES / 8 * 9 {
        return None;
    }
    // Cheap rejection before decoding a large paste: the first symbols of
    // every supported signature (PNG, JPEG, GIF, WEBP).
    let known_start = ["iVBORw0KGgo", "/9j/", "_9j_", "R0lGOD", "UklGR"]
        .iter()
        .any(|prefix| body.starts_with(prefix));
    if !known_start {
        return None;
    }
    let bytes = decode_base64(body)?;
    if bytes.len() > MAX_IMAGE_BYTES {
        return None;
    }
    let extension = image_extension(&bytes)?;
    Some(PastedImage { extension, bytes })
}

/// Directory for pasted images: per user, outside every project.
pub fn image_dir() -> Option<PathBuf> {
    dirs::cache_dir().map(|dir| dir.join("ai-workbench").join("pasted-images"))
}

/// Write the image into `dir` and return its path. The directory is created
/// private (0700) and the file 0600 — a screenshot may show anything.
pub fn save_in(dir: &Path, image: &PastedImage) -> std::io::Result<PathBuf> {
    create_private_dir(dir)?;
    prune_old(dir, SystemTime::now());

    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // `create_new` never overwrites; the sequence number separates pastes
    // within one second, the process id separates parallel instances.
    for _ in 0..16 {
        let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let name = format!(
            "{FILE_PREFIX}{seconds}-{}-{sequence}.{}",
            std::process::id(),
            image.extension
        );
        let path = dir.join(name);
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        match options.open(&path) {
            Ok(mut file) => {
                if let Err(e) = file.write_all(&image.bytes) {
                    // Do not leave a truncated image behind (disk full).
                    drop(file);
                    let _ = std::fs::remove_file(&path);
                    return Err(e);
                }
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "no free file name for the pasted image",
    ))
}

/// Decode-and-save in the default directory.
pub fn save(image: &PastedImage) -> std::io::Result<PathBuf> {
    let dir = image_dir()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no cache directory"))?;
    save_in(&dir, image)
}

fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir)?;
    // `create` leaves an existing directory as it is — tighten it, so the
    // file names are not listable by other users of a shared host either.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// The path as text a shell and an agent prompt both read as one word:
/// everything outside a conservative safe set is backslash-escaped, the way
/// terminals escape a dropped file. `None` for a path that is not UTF-8 —
/// it could not be typed faithfully.
pub fn path_for_paste(path: &Path) -> Option<String> {
    let text = path.to_str()?;
    let mut out = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        if c.is_control() {
            return None;
        }
        let safe =
            c.is_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | '+' | '@' | ':' | ',' | '%');
        if !safe {
            out.push('\\');
        }
        out.push(c);
    }
    Some(out)
}

/// Remove our own files older than [`KEEP_FOR`]. Best effort: a file that
/// cannot be inspected or removed is left alone.
fn prune_old(dir: &Path, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !name.to_string_lossy().starts_with(FILE_PREFIX) {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        let old = meta
            .modified()
            .ok()
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age > KEEP_FOR);
        if old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A valid 1×1 PNG.
    const PNG_B64: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

    fn encode(bytes: &[u8]) -> String {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let b = [
                chunk[0],
                *chunk.get(1).unwrap_or(&0),
                *chunk.get(2).unwrap_or(&0),
            ];
            let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
            out.push(ALPHABET[(n >> 18) as usize & 63] as char);
            out.push(ALPHABET[(n >> 12) as usize & 63] as char);
            out.push(if chunk.len() > 1 {
                ALPHABET[(n >> 6) as usize & 63] as char
            } else {
                '='
            });
            out.push(if chunk.len() > 2 {
                ALPHABET[n as usize & 63] as char
            } else {
                '='
            });
        }
        out
    }

    #[test]
    fn base64_round_trips_every_tail_length() {
        for len in 0..10usize {
            let bytes: Vec<u8> = (0..len as u8)
                .map(|i| i.wrapping_mul(37).wrapping_add(200))
                .collect();
            assert_eq!(
                decode_base64(&encode(&bytes)),
                Some(bytes.clone()),
                "len {len}"
            );
            let unpadded = encode(&bytes).trim_end_matches('=').to_string();
            assert_eq!(decode_base64(&unpadded), Some(bytes), "unpadded len {len}");
        }
    }

    #[test]
    fn base64_rejects_garbage() {
        assert_eq!(decode_base64("AAA*"), None);
        assert_eq!(decode_base64("A"), None);
        assert_eq!(decode_base64("AA=A"), None);
        assert_eq!(decode_base64("AAA=="), None);
        // Non-zero leftover bits: not produced by any encoder.
        assert_eq!(decode_base64("AB=="), None);
    }

    #[test]
    fn png_paste_is_recognized() {
        let image = decode_image_paste(PNG_B64).expect("png");
        assert_eq!(image.extension, "png");
        assert!(image.bytes.starts_with(b"\x89PNG"));
    }

    #[test]
    fn wrapped_lines_and_data_url_are_accepted() {
        let wrapped: String = PNG_B64
            .as_bytes()
            .chunks(20)
            .map(|c| std::str::from_utf8(c).unwrap())
            .collect::<Vec<_>>()
            .join("\r\n");
        let plain = decode_image_paste(PNG_B64).unwrap();
        assert_eq!(decode_image_paste(&format!("  {wrapped}\n")), Some(plain));
        let url = format!("data:image/png;base64,{PNG_B64}");
        assert_eq!(decode_image_paste(&url).unwrap().extension, "png");
    }

    #[test]
    fn other_formats_are_recognized() {
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0];
        jpeg.resize(60, 7);
        assert_eq!(decode_image_paste(&encode(&jpeg)).unwrap().extension, "jpg");
        let mut gif = b"GIF89a".to_vec();
        gif.resize(60, 1);
        assert_eq!(decode_image_paste(&encode(&gif)).unwrap().extension, "gif");
        let mut webp = b"RIFF\x10\x00\x00\x00WEBPVP8 ".to_vec();
        webp.resize(60, 2);
        assert_eq!(
            decode_image_paste(&encode(&webp)).unwrap().extension,
            "webp"
        );
    }

    #[test]
    fn data_url_header_must_be_a_header() {
        // Whitespace after the comma is fine.
        let spaced = format!("data:image/png;base64,\n{PNG_B64}");
        assert!(decode_image_paste(&spaced).is_some());
        // Text in front of a later data URL must not be dropped silently.
        let mixed = format!("data:image/svg+xml,<svg/>\nFallback: data:image/png;base64,{PNG_B64}");
        assert_eq!(decode_image_paste(&mixed), None);
    }

    #[test]
    fn pasted_path_is_one_shell_word() {
        assert_eq!(
            path_for_paste(Path::new("/home/a/.cache/x/pasted-image-1.png")).as_deref(),
            Some("/home/a/.cache/x/pasted-image-1.png")
        );
        assert_eq!(
            path_for_paste(Path::new("/Users/Jane Doe/$x;(y)/ü.png")).as_deref(),
            Some("/Users/Jane\\ Doe/\\$x\\;\\(y\\)/ü.png")
        );
        assert_eq!(path_for_paste(Path::new("/tmp/a\nb.png")), None);
    }

    #[test]
    fn existing_directory_is_tightened() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("images");
        std::fs::create_dir(&target).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755)).unwrap();
            save_in(&target, &decode_image_paste(PNG_B64).unwrap()).unwrap();
            let mode = std::fs::metadata(&target).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o700);
        }
    }

    #[test]
    fn ordinary_text_is_left_alone() {
        assert_eq!(decode_image_paste("git commit -m 'fix the thing'"), None);
        assert_eq!(decode_image_paste(""), None);
        // Base64 of something that is not an image.
        let text = encode(&[b'x'; 90]);
        assert_eq!(decode_image_paste(&text), None);
        // Starts like a PNG but continues as prose.
        let prose = format!(
            "iVBORw0KGgo is how a PNG starts in Base64, {}",
            "a".repeat(60)
        );
        assert_eq!(decode_image_paste(&prose), None);
        // A truncated paste must not produce a broken file.
        assert_eq!(decode_image_paste(&PNG_B64[..PNG_B64.len() - 3]), None);
    }

    #[test]
    fn save_writes_a_private_file_and_never_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("nested").join("images");
        let image = decode_image_paste(PNG_B64).unwrap();
        let first = save_in(&target, &image).unwrap();
        let second = save_in(&target, &image).unwrap();
        assert_ne!(first, second);
        assert_eq!(std::fs::read(&first).unwrap(), image.bytes);
        assert_eq!(first.extension().unwrap(), "png");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let file_mode = std::fs::metadata(&first).unwrap().permissions().mode() & 0o777;
            let dir_mode = std::fs::metadata(&target).unwrap().permissions().mode() & 0o777;
            assert_eq!(file_mode, 0o600);
            assert_eq!(dir_mode, 0o700);
        }
    }

    #[test]
    fn pruning_removes_only_old_files_of_our_own() {
        let dir = tempfile::tempdir().unwrap();
        let ours = dir.path().join(format!("{FILE_PREFIX}1-1-0.png"));
        let foreign = dir.path().join("notes.txt");
        std::fs::write(&ours, b"x").unwrap();
        std::fs::write(&foreign, b"x").unwrap();
        prune_old(dir.path(), SystemTime::now());
        assert!(ours.exists(), "fresh file stays");
        prune_old(
            dir.path(),
            SystemTime::now() + KEEP_FOR + Duration::from_secs(60),
        );
        assert!(!ours.exists(), "old file goes");
        assert!(foreign.exists(), "foreign file stays");
    }
}
