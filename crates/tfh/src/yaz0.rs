//! Yaz0, the compression the game's .szs archives come in

/// the bytes a Yaz0 stream holds, none when it isn't one or ends early
pub fn decompress(data: &[u8]) -> Option<Vec<u8>> {
    if data.get(..4)? != b"Yaz0" {
        return None;
    }
    let size = u32::from_be_bytes(data.get(4..8)?.try_into().ok()?) as usize;
    let mut out = Vec::with_capacity(size);
    let mut at = 16;
    while out.len() < size {
        let flags = *data.get(at)?;
        at += 1;
        for bit in (0..8).rev() {
            if out.len() >= size {
                break;
            }
            if flags >> bit & 1 == 1 {
                out.push(*data.get(at)?);
                at += 1;
                continue;
            }
            let (first, second) = (*data.get(at)? as usize, *data.get(at + 1)? as usize);
            at += 2;
            let back = ((first & 0xF) << 8 | second) + 1;
            let length = match first >> 4 {
                0 => {
                    at += 1;
                    *data.get(at - 1)? as usize + 0x12
                }
                short => short + 2,
            };
            let start = out.len().checked_sub(back)?;
            // a copy can overlap what it's writing, so it goes a byte at a time
            for index in start..start + length {
                out.push(out[index]);
            }
        }
    }
    Some(out)
}

/// a Yaz0 stream of data that copies every byte as it is, the game reads it like any other
pub fn store(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(16 + data.len() + data.len().div_ceil(8));
    out.extend_from_slice(b"Yaz0");
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(&[0; 8]);
    for group in data.chunks(8) {
        out.push(0xFF);
        out.extend_from_slice(group);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_data_comes_back() {
        let data: Vec<u8> = (0..1000u32).map(|value| (value * 7 % 251) as u8).collect();
        assert_eq!(decompress(&store(&data)), Some(data));
        assert_eq!(decompress(&store(&[])), Some(Vec::new()));
    }

    /// "abcabcabc...": three literals, then one copy reaching back three bytes over itself
    #[test]
    fn copies_can_overlap() {
        let stream = [b"Yaz0".as_slice(), &12u32.to_be_bytes(), &[0; 8], &[0b1110_0000, b'a', b'b', b'c', 0x70, 0x02]].concat();
        assert_eq!(decompress(&stream).as_deref(), Some(b"abcabcabcabc".as_slice()));
    }

    #[test]
    fn other_data_is_refused() {
        assert_eq!(decompress(b"SARC"), None);
        assert_eq!(decompress(&[b"Yaz0".as_slice(), &[0, 0, 0, 9], &[0; 8], &[0xFF, 1]].concat()), None, "ends early");
    }
}
