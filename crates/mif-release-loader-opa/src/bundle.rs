//! The bundle file: a gzipped tar, written the same way every time.
//!
//! The same entries always give the same bytes. Every tar header carries
//! modification time 0, owner and group 0, mode 0644, and no user or group
//! name; the gzip header carries modification time 0 and no file name.

use std::collections::BTreeMap;
use std::io::{self, Read, Write};

use flate2::read::GzDecoder;
use flate2::{Compression, GzBuilder};

/// The value of the gzip header's operating system byte that means unknown,
/// so the bytes do not depend on where the bundle was written.
const GZIP_OS_UNKNOWN: u8 = 255;

/// The tar header of one entry. The name is written with a leading slash,
/// as `opa build` writes it.
fn header(name: &str, size: u64) -> io::Result<tar::Header> {
    let mut header = tar::Header::new_ustar();
    let path = format!("/{name}");
    let field = &mut header.as_old_mut().name;
    let Some(slot) = field.get_mut(..path.len()) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("the entry name {name} is too long for a tar header"),
        ));
    };
    slot.copy_from_slice(path.as_bytes());
    header.set_entry_type(tar::EntryType::Regular);
    header.set_size(size);
    header.set_mode(0o644);
    header.set_uid(0);
    header.set_gid(0);
    header.set_mtime(0);
    header.set_cksum();
    Ok(header)
}

/// Packs `entries`, in the order given, into the bytes of a bundle file.
pub fn pack(entries: &[(String, Vec<u8>)]) -> io::Result<Vec<u8>> {
    let gzip = GzBuilder::new()
        .mtime(0)
        .operating_system(GZIP_OS_UNKNOWN)
        .write(Vec::new(), Compression::default());
    let mut archive = tar::Builder::new(gzip);
    for (name, bytes) in entries {
        let size = u64::try_from(bytes.len())
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
        archive.append(&header(name, size)?, bytes.as_slice())?;
    }
    let mut gzip = archive.into_inner()?;
    gzip.flush()?;
    gzip.finish()
}

/// The entries of a bundle file, by path within the bundle with no leading
/// slash. Only regular files are entries.
pub fn unpack(bytes: &[u8]) -> io::Result<BTreeMap<String, Vec<u8>>> {
    let mut archive = tar::Archive::new(GzDecoder::new(bytes));
    let mut entries = BTreeMap::new();
    for entry in archive.entries()? {
        let mut entry = entry?;
        if entry.header().entry_type() != tar::EntryType::Regular {
            continue;
        }
        let path = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
        let name = path
            .trim_start_matches("./")
            .trim_start_matches('/')
            .to_owned();
        let mut content = Vec::new();
        entry.read_to_end(&mut content)?;
        entries.insert(name, content);
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries() -> Vec<(String, Vec<u8>)> {
        vec![
            (".manifest".to_owned(), b"{}".to_vec()),
            ("data.json".to_owned(), b"{\"a\":1}".to_vec()),
        ]
    }

    #[test]
    fn packing_twice_gives_the_same_bytes_and_unpacking_gives_the_entries_back() -> io::Result<()> {
        let bytes = pack(&entries())?;
        assert_eq!(bytes, pack(&entries())?);
        let held: Vec<(String, Vec<u8>)> = unpack(&bytes)?.into_iter().collect();
        assert_eq!(held, entries());
        Ok(())
    }

    #[test]
    fn the_gzip_header_holds_no_time_and_no_name() -> io::Result<()> {
        let bytes = pack(&entries())?;
        // Magic, deflate, no flags, four bytes of time, then the system byte.
        assert_eq!(bytes.get(..8), Some(&[0x1f, 0x8b, 8, 0, 0, 0, 0, 0][..]));
        assert_eq!(bytes.get(9), Some(&GZIP_OS_UNKNOWN));
        Ok(())
    }

    #[test]
    fn bytes_that_are_not_a_gzipped_tar_are_refused() {
        assert!(unpack(b"not a bundle").is_err());
        assert!(unpack(b"").is_err());
    }
}
