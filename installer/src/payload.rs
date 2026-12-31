//! Where the files to install come from: packed into this exe at build time (`LANTUN_PAYLOAD`), or a
//! folder named on the command line, which is how the setup is tried out.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use crate::engine::{Fail, Payload, UNINSTALLER};

/// Deflate of: u64 total, then per file u32 name length, name, u64 size, bytes; a 0 length ends it.
pub const PACKED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.bin"));

pub struct Packed;

fn number<const N: usize>(from: &mut impl Read) -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    from.read_exact(&mut bytes)?;
    Ok(bytes)
}

impl Payload for Packed {
    fn total(&mut self) -> io::Result<u64> {
        Ok(u64::from_le_bytes(number(&mut flate2::read::DeflateDecoder::new(PACKED))?))
    }
    fn files(
        &mut self,
        each: &mut dyn FnMut(&str, &mut dyn Read) -> Result<(), Fail>,
    ) -> Result<(), Fail> {
        let mut stream = flate2::read::DeflateDecoder::new(PACKED);
        number::<8>(&mut stream)?;
        loop {
            let length = u32::from_le_bytes(number(&mut stream)?) as usize;
            if length == 0 {
                return Ok(());
            }
            let mut name = vec![0; length];
            stream.read_exact(&mut name)?;
            let size = u64::from_le_bytes(number(&mut stream)?);
            let mut body = (&mut stream).take(size);
            each(&String::from_utf8_lossy(&name), &mut body)?;
            io::copy(&mut body, &mut io::sink())?; // whatever was not read
        }
    }
}

pub struct Folder(pub PathBuf);

fn walk(dir: &Path, found: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            walk(&path, found)?;
        } else if path.file_name().is_some_and(|n| n != UNINSTALLER) {
            found.push(path);
        }
    }
    Ok(())
}

impl Payload for Folder {
    fn total(&mut self) -> io::Result<u64> {
        let mut found = Vec::new();
        walk(&self.0, &mut found)?;
        found.iter().map(|p| fs::metadata(p).map(|m| m.len())).sum()
    }
    fn files(
        &mut self,
        each: &mut dyn FnMut(&str, &mut dyn Read) -> Result<(), Fail>,
    ) -> Result<(), Fail> {
        let mut found = Vec::new();
        walk(&self.0, &mut found)?;
        found.sort();
        for path in found {
            let name = path
                .strip_prefix(&self.0)
                .map_err(io::Error::other)?
                .to_string_lossy()
                .replace('\\', "/");
            each(&name, &mut fs::File::open(&path)?)?;
        }
        Ok(())
    }
}
