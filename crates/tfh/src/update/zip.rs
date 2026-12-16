//! one file out of a zip, found thru its central directory, stored or deflated

use std::io::Read;

const END: u32 = 0x0605_4B50;
const ENTRY: u32 = 0x0201_4B50;
const LOCAL: u32 = 0x0403_4B50;
/// the end record and the longest comment it can have
const END_SEARCH: usize = 22 + 0xFFFF;

fn u16_at(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?) as usize)
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// the file whose name is wanted, in any folder of the zip; Windows' own zips may part folders w/ backslashes
pub fn read(zip: &[u8], wanted: &str) -> Result<Vec<u8>, String> {
    let broken = || "the zip is broken".to_owned();
    let search = zip.len().saturating_sub(END_SEARCH);
    let end = (search..zip.len().saturating_sub(21)).rev().find(|&at| u32_at(zip, at) == Some(END)).ok_or_else(broken)?;
    let entries = u16_at(zip, end + 10).ok_or_else(broken)?;
    let mut at = u32_at(zip, end + 16).ok_or_else(broken)? as usize;
    for _ in 0..entries {
        if u32_at(zip, at) != Some(ENTRY) {
            return Err(broken());
        }
        let field = |offset| u32_at(zip, at + offset).ok_or_else(broken);
        let method = u16_at(zip, at + 10).ok_or_else(broken)?;
        let (crc, packed, size, local) = (field(16)?, field(20)? as usize, field(24)? as usize, field(42)? as usize);
        let name_length = u16_at(zip, at + 28).ok_or_else(broken)?;
        let skip = name_length + u16_at(zip, at + 30).ok_or_else(broken)? + u16_at(zip, at + 32).ok_or_else(broken)?;
        let name = zip.get(at + 46..at + 46 + name_length).ok_or_else(broken)?;
        at += 46 + skip;
        if name.rsplit(|&byte| byte == b'/' || byte == b'\\').next() != Some(wanted.as_bytes()) {
            continue;
        }
        if u32_at(zip, local) != Some(LOCAL) {
            return Err(broken());
        }
        let start = local + 30 + u16_at(zip, local + 26).ok_or_else(broken)? + u16_at(zip, local + 28).ok_or_else(broken)?;
        let data = zip.get(start..start + packed).ok_or_else(broken)?;
        let file = match method {
            0 => data.to_vec(),
            8 => {
                let mut file = Vec::with_capacity(size);
                flate2::read::DeflateDecoder::new(data).take(size as u64 + 1).read_to_end(&mut file).map_err(|error| format!("{wanted} didn't unpack, {error}"))?;
                file
            }
            _ => return Err(format!("{wanted} is packed in a way this can't unpack")),
        };
        let mut check = flate2::Crc::new();
        check.update(&file);
        if file.len() != size || check.sum() != crc {
            return Err(format!("{wanted} came out of the zip damaged"));
        }
        return Ok(file);
    }
    Err(format!("the zip has no {wanted}"))
}

/// a zip of files, each deflated, the way Windows makes them but w/ forward slashes
#[cfg(test)]
pub fn make(files: &[(&str, &[u8])]) -> Vec<u8> {
    use std::io::Write;
    let (mut zip, mut directory) = (Vec::new(), Vec::new());
    for (name, file) in files {
        let mut packer = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        packer.write_all(file).unwrap();
        let packed = packer.finish().unwrap();
        let mut crc = flate2::Crc::new();
        crc.update(file);
        let fields = |zip: &mut Vec<u8>| {
            for value in [20u16, 0, 8, 0, 0] {
                zip.extend(value.to_le_bytes());
            }
            for value in [crc.sum(), packed.len() as u32, file.len() as u32] {
                zip.extend(value.to_le_bytes());
            }
            zip.extend((name.len() as u16).to_le_bytes());
            zip.extend(0u16.to_le_bytes());
        };
        let local = zip.len() as u32;
        zip.extend(LOCAL.to_le_bytes());
        fields(&mut zip);
        zip.extend(name.as_bytes());
        zip.extend(&packed);
        directory.extend(ENTRY.to_le_bytes());
        directory.extend(20u16.to_le_bytes());
        fields(&mut directory);
        directory.extend([0; 10]);
        directory.extend(local.to_le_bytes());
        directory.extend(name.as_bytes());
    }
    let start = zip.len() as u32;
    zip.extend(&directory);
    zip.extend(END.to_le_bytes());
    zip.extend([0; 4]);
    zip.extend((files.len() as u16).to_le_bytes());
    zip.extend((files.len() as u16).to_le_bytes());
    zip.extend((directory.len() as u32).to_le_bytes());
    zip.extend(start.to_le_bytes());
    zip.extend(0u16.to_le_bytes());
    zip
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_comes_out_whole_from_any_folder() {
        let program = b"MZ the program, the program, the program".repeat(50);
        let zip = make(&[("LICENSE", b"MIT"), ("Tri-Force-Madness\\Tri-Force-Madness.exe", &program)]);
        assert_eq!(read(&zip, "Tri-Force-Madness.exe").unwrap(), program);
        assert_eq!(read(&zip, "LICENSE").unwrap(), b"MIT");
        assert!(read(&zip, "missing.txt").is_err());
    }

    #[test]
    fn a_damaged_zip_is_refused() {
        let mut zip = make(&[("Tri-Force-Madness.exe", &b"MZ".repeat(400))]);
        assert!(read(&zip[..zip.len() / 2], "Tri-Force-Madness.exe").is_err());
        zip[30 + "Tri-Force-Madness.exe".len() + 2] ^= 0xFF;
        assert!(read(&zip, "Tri-Force-Madness.exe").is_err());
    }
}
