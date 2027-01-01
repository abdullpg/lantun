//! Where the files to install come from: packed onto the end of this exe (`--pack`), or a folder
//! named on the command line, which is how the setup is tried out.
//!
//! A packed setup is `exe + xz(stream) + u64 length + MAGIC`. The stream is: u64 total, then per
//! file u32 name length, name, u64 size, bytes; a 0 length ends it. The uninstaller left on the PC
//! is the exe without the stream and with a length of 0: still a real setup, just empty.

use std::fs;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use liblzma::read::XzDecoder;
use liblzma::stream::{Check, Filters, LzmaOptions, Stream};
use liblzma::write::XzEncoder;

use crate::engine::{Fail, Payload, UNINSTALLER};

const MAGIC: &[u8; 8] = b"LNTNPAY1";
const FOOTER: u64 = 16;

/// Where the packed stream sits in a setup exe. `None`: this exe was never packed (a try-out).
#[derive(Clone, Copy)]
pub struct Overlay {
    pub start: u64,
    pub len: u64,
}

pub fn overlay(exe: &Path) -> Option<Overlay> {
    let mut file = fs::File::open(exe).ok()?;
    let size = file.seek(SeekFrom::End(0)).ok()?;
    file.seek(SeekFrom::Start(size.checked_sub(FOOTER)?)).ok()?;
    let len = u64::from_le_bytes(number(&mut file).ok()?);
    if &number::<8>(&mut file).ok()? != MAGIC {
        return None;
    }
    Some(Overlay { start: size.checked_sub(FOOTER)?.checked_sub(len)?, len })
}

fn footer(len: u64) -> Vec<u8> {
    [&len.to_le_bytes()[..], MAGIC].concat()
}

/// The uninstaller to leave behind, and its size: this exe without what it installs.
pub fn stub(exe: &Path) -> io::Result<(impl Read, u64)> {
    let file = fs::File::open(exe)?;
    let size = file.metadata()?.len();
    let (keep, tail) = match overlay(exe) {
        Some(packed) => (packed.start, footer(0)),
        None => (size, Vec::new()),
    };
    let total = keep + tail.len() as u64;
    Ok((file.take(keep).chain(io::Cursor::new(tail)), total))
}

pub struct Packed(pub PathBuf, pub Overlay);

impl Packed {
    fn stream(&self) -> io::Result<impl Read> {
        let mut file = fs::File::open(&self.0)?;
        file.seek(SeekFrom::Start(self.1.start))?;
        Ok(XzDecoder::new(io::BufReader::new(file).take(self.1.len)))
    }
}

fn number<const N: usize>(from: &mut impl Read) -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    from.read_exact(&mut bytes)?;
    Ok(bytes)
}

impl Payload for Packed {
    fn total(&mut self) -> io::Result<u64> {
        Ok(u64::from_le_bytes(number(&mut self.stream()?)?))
    }
    fn files(
        &mut self,
        each: &mut dyn FnMut(&str, &mut dyn Read) -> Result<(), Fail>,
    ) -> Result<(), Fail> {
        let mut stream = self.stream()?;
        number::<8>(&mut stream)?;
        loop {
            let length = u32::from_le_bytes(number(&mut stream)?) as usize;
            if length == 0 {
                return Ok(());
            }
            // a damaged download must not make us ask for gigabytes
            if length > 4096 {
                return Err(io::Error::from(io::ErrorKind::InvalidData).into());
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

/// Write `out`: the setup `exe` with the files in `folder` packed onto it.
pub fn pack(exe: &Path, folder: &Path, out: &Path) -> io::Result<()> {
    let mut found = Vec::new();
    walk(folder, &mut found)?;
    found.sort();
    if !found.iter().any(|f| f.ends_with(crate::engine::APP_EXE)) {
        return Err(io::Error::other("the folder to pack has no lantun.exe"));
    }
    let total = Folder(folder.into()).total()?;

    // the x86 filter rewrites call addresses, so LZMA finds more repeats in machine code
    let mut options = LzmaOptions::new_preset(9)?;
    options.dict_size(1 << 26);
    let mut filters = Filters::new();
    filters.x86().lzma2(&options);

    let mut file = io::BufWriter::new(fs::File::create(out)?);
    // a packed setup can be the source: only its own exe part is copied
    let keep = overlay(exe).map_or(fs::metadata(exe)?.len(), |p| p.start);
    io::copy(&mut fs::File::open(exe)?.take(keep), &mut file)?;
    let before = file.stream_position()?;
    let mut stream =
        XzEncoder::new_stream(file, Stream::new_stream_encoder(&filters, Check::Crc64)?);
    stream.write_all(&total.to_le_bytes())?;
    for path in found {
        let name = path.strip_prefix(folder).map_err(io::Error::other)?;
        let name = name.to_string_lossy().replace('\\', "/");
        stream.write_all(&(name.len() as u32).to_le_bytes())?;
        stream.write_all(name.as_bytes())?;
        stream.write_all(&fs::metadata(&path)?.len().to_le_bytes())?;
        io::copy(&mut fs::File::open(&path)?, &mut stream)?;
    }
    stream.write_all(&0u32.to_le_bytes())?;
    let mut file = stream.finish()?;
    let len = file.stream_position()? - before;
    file.write_all(&footer(len))?;
    file.flush()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_packed_comes_out_and_the_uninstaller_leaves_it_behind() {
        let root = std::env::temp_dir().join(format!("lantun-pack-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let folder = root.join("app");
        fs::create_dir_all(folder.join("vcruntime")).unwrap();
        fs::write(folder.join("lantun.exe"), "the app".repeat(1000)).unwrap();
        fs::write(folder.join("vcruntime").join("a.dll"), "a library").unwrap();
        let (exe, out) = (root.join("setup.exe"), root.join("packed.exe"));
        fs::write(&exe, "MZ the setup itself").unwrap();
        assert!(overlay(&exe).is_none(), "an unpacked setup is a try-out");

        pack(&exe, &folder, &out).unwrap();
        let packed = overlay(&out).expect("packed");
        assert_eq!(packed.start, fs::metadata(&exe).unwrap().len());
        let mut files = Packed(out.clone(), packed);
        assert_eq!(files.total().unwrap(), 7009);
        let mut got = Vec::new();
        files
            .files(&mut |name, body| {
                let mut text = String::new();
                body.read_to_string(&mut text)?;
                got.push((name.to_string(), text.len()));
                Ok(())
            })
            .unwrap();
        assert_eq!(got, [("lantun.exe".to_string(), 7000), ("vcruntime/a.dll".to_string(), 9)]);

        let (mut reader, size) = stub(&out).unwrap();
        let mut kept = Vec::new();
        reader.read_to_end(&mut kept).unwrap();
        assert_eq!(kept.len() as u64, size);
        assert!(kept.starts_with(b"MZ the setup itself"));
        let left = root.join("uninstall.exe");
        fs::write(&left, kept).unwrap();
        assert_eq!(
            overlay(&left).map(|p| p.len),
            Some(0),
            "still a real setup, with nothing in it"
        );
        let _ = fs::remove_dir_all(&root);
    }
}
