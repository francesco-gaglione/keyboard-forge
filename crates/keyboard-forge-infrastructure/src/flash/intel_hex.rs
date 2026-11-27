//! Minimal Intel HEX reader (ErgoDox EZ firmware files).

/// Contiguous memory segments `(address, bytes)`.
pub fn parse(text: &str) -> Result<Vec<(u32, Vec<u8>)>, String> {
    let mut segments: Vec<(u32, Vec<u8>)> = Vec::new();
    let mut base: u32 = 0;
    for (n, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let hex = line
            .strip_prefix(':')
            .ok_or_else(|| format!("line {}: missing ':'", n + 1))?;
        if !hex.is_ascii() {
            return Err(format!("line {}: not hexadecimal", n + 1));
        }
        if hex.len() % 2 != 0 {
            return Err(format!("line {}: odd length", n + 1));
        }
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
            .collect::<Result<_, _>>()
            .map_err(|_| format!("line {}: not hexadecimal", n + 1))?;
        if bytes.len() < 5 {
            return Err(format!("line {}: too short", n + 1));
        }
        let sum = bytes.iter().fold(0u8, |a, b| a.wrapping_add(*b));
        if sum != 0 {
            return Err(format!("line {}: bad checksum", n + 1));
        }
        let len = bytes[0] as usize;
        if bytes.len() != len + 5 {
            return Err(format!("line {}: wrong byte count", n + 1));
        }
        let addr = u16::from_be_bytes([bytes[1], bytes[2]]) as u32;
        let data = &bytes[4..4 + len];
        match bytes[3] {
            0x00 => {
                let at = base
                    .checked_add(addr)
                    .filter(|a| a.checked_add(len as u32).is_some())
                    .ok_or_else(|| format!("line {}: address out of range", n + 1))?;
                match segments.last_mut() {
                    Some((start, buf)) if u64::from(*start) + buf.len() as u64 == u64::from(at) => {
                        buf.extend_from_slice(data)
                    }
                    _ => segments.push((at, data.to_vec())),
                }
            }
            0x01 => break,
            0x02 if len == 2 => base = (u16::from_be_bytes([data[0], data[1]]) as u32) << 4,
            0x04 if len == 2 => base = (u16::from_be_bytes([data[0], data[1]]) as u32) << 16,
            0x03 | 0x05 => {}
            t => return Err(format!("line {}: unknown record type {t:#04x}", n + 1)),
        }
    }
    if segments.is_empty() {
        return Err("no data records".into());
    }
    Ok(segments)
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_records() {
        let hex = ":0400000001020304F2\n:0400040005060708DE\n:00000001FF\n";
        let seg = super::parse(hex).unwrap();
        assert_eq!(seg, vec![(0, vec![1, 2, 3, 4, 5, 6, 7, 8])]);
        assert!(super::parse(":0400000001020304F3\n").is_err());
    }

    #[test]
    fn rejects_malformed_lines() {
        for bad in [
            ":",
            ":00",
            ":0400000001020304\n",
            ":04000000010203\n",
            ":0A00000001\n",
            ":0400000001020304F\n",
            ":04000000é1020304F2\n",
            ":0200000400\n",
            "garbage\n",
            "",
            ":00000001FF\n",
        ] {
            assert!(super::parse(bad).is_err(), "{bad:?}");
        }
        // Base 0xFFFF0000 + offset 0xFFFF + 4 bytes overflows u32.
        assert!(super::parse(":02000004FFFF FC\n:04FFFF0001020304FD\n".replace(' ', "").as_str()).is_err());
    }
}
