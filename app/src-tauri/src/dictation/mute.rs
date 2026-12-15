//! Finds the mute toggle shortcut a voice app already uses, in the format of the dictation
//! shortcuts ("Ctrl+Shift+M").

use std::path::{Path, PathBuf};

pub fn detect(exe: &str) -> Option<String> {
    let exe = exe.to_ascii_lowercase();
    match exe.trim_end_matches(".exe") {
        name @ ("discord" | "discordptb" | "discordcanary" | "discorddevelopment") => discord(&dirs::config_dir()?.join(name)),
        // Windows' own call mute, which the new Teams registers for.
        "ms-teams" | "teams" => Some("Alt+Super+K".into()),
        _ => None,
    }
}

/// Discord keeps its keybinds in the web storage (LevelDB) of its Electron profile. The newest
/// file holding the `keybinds` entry has its current value.
fn discord(profile: &Path) -> Option<String> {
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(profile.join("Local Storage").join("leveldb"))
        .ok()?
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "log" || x == "ldb"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0));
    files.iter().find_map(|(_, p)| {
        let raw = std::fs::read(p).ok()?;
        let bytes = if p.extension().is_some_and(|x| x == "ldb") { leveldb_table(&raw)? } else { raw };
        from_storage(&bytes)
    })?
}

/// Outer None: no keybinds entry here. Inner None: keybinds without a usable mute toggle.
fn from_storage(bytes: &[u8]) -> Option<Option<String>> {
    // Values are Latin-1 or UTF-16LE: dropping NULs makes both searchable as ASCII.
    let text: Vec<u8> = bytes.iter().copied().filter(|b| *b != 0).collect();
    let key = b"keybinds";
    let value = (0..text.len().saturating_sub(key.len())).rev().filter(|i| text[*i..].starts_with(key)).find_map(|i| {
        let start = i + key.len() + text.get(i + key.len()..)?.iter().take(4).position(|c| *c == b'{')?;
        balanced(&text, start)
    })?;
    let needle = br#""action":"TOGGLE_MUTE""#;
    let Some(pos) = value.windows(needle.len()).position(|w| w == needle) else { return Some(None) };
    Some(enclosing_object(value, pos).and_then(|o| serde_json::from_slice(o).ok()).and_then(|o: serde_json::Value| shortcut(&o)))
}

fn shortcut(obj: &serde_json::Value) -> Option<String> {
    if obj.get("enabled").and_then(|v| v.as_bool()) == Some(false) {
        return None;
    }
    let mut keys: Vec<&'static str> = Vec::new();
    let mut main = None;
    for k in obj.get("shortcut")?.as_array()? {
        let k = k.as_array()?;
        // 0: keyboard. Mouse and gamepad buttons cannot be sent.
        if k.first()?.as_u64()? != 0 {
            return None;
        }
        match key_name(k.get(1)?.as_u64()? as u16)? {
            Key::Mod(m) => keys.push(m),
            Key::Main(n) => main = Some(n),
        }
    }
    let main = main?;
    let order = ["Ctrl", "Alt", "Shift", "Super"];
    keys.sort_by_key(|m| order.iter().position(|o| o == m));
    keys.dedup();
    Some(keys.into_iter().map(String::from).chain(std::iter::once(main)).collect::<Vec<_>>().join("+"))
}

fn varint(b: &[u8], i: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let c = *b.get(*i)?;
        *i += 1;
        v |= ((c & 0x7F) as u64) << shift;
        if c < 0x80 {
            return Some(v);
        }
    }
    None
}

/// Every data block of a LevelDB table, uncompressed and concatenated in key order.
fn leveldb_table(f: &[u8]) -> Option<Vec<u8>> {
    let block = |i: &mut usize| -> Option<Vec<u8>> {
        let (off, len) = (varint(f, i)? as usize, varint(f, i)? as usize);
        let data = f.get(off..off.checked_add(len)?)?;
        match f.get(off + len)? {
            0 => Some(data.to_vec()),
            1 => snappy(data),
            _ => None,
        }
    };
    let mut i = f.len().checked_sub(48)?;
    varint(f, &mut i)?;
    varint(f, &mut i)?;
    let index = block(&mut i)?;
    let restarts = u32::from_le_bytes(index.get(index.len().checked_sub(4)?..)?.try_into().ok()?) as usize;
    let end = index.len().checked_sub(4 + 4 * restarts)?;
    let mut out = Vec::new();
    let mut i = 0;
    while i < end {
        let (_shared, unshared, vlen) = (varint(&index, &mut i)?, varint(&index, &mut i)? as usize, varint(&index, &mut i)? as usize);
        i += unshared;
        let handle = index.get(i..i + vlen)?;
        let mut h = 0;
        let (off, len) = (varint(handle, &mut h)? as usize, varint(handle, &mut h)? as usize);
        let data = f.get(off..off.checked_add(len)?)?;
        match f.get(off + len) {
            Some(0) => out.extend_from_slice(data),
            Some(1) => out.extend(snappy(data).unwrap_or_default()),
            _ => {}
        }
        i += vlen;
    }
    Some(out)
}

/// Raw Snappy block, as LevelDB writes it.
fn snappy(src: &[u8]) -> Option<Vec<u8>> {
    let mut i = 0;
    let n = varint(src, &mut i)? as usize;
    let mut out: Vec<u8> = Vec::with_capacity(n.min(1 << 24));
    while i < src.len() {
        let tag = src[i];
        i += 1;
        let (len, off) = match tag & 3 {
            0 => {
                let mut len = (tag >> 2) as usize + 1;
                if len > 60 {
                    let w = len - 60;
                    len = src.get(i..i + w)?.iter().rev().fold(0usize, |a, b| a << 8 | *b as usize) + 1;
                    i += w;
                }
                out.extend_from_slice(src.get(i..i + len)?);
                i += len;
                continue;
            }
            1 => {
                let off = ((tag as usize >> 5) << 8) | *src.get(i)? as usize;
                i += 1;
                (4 + ((tag >> 2) & 7) as usize, off)
            }
            2 => {
                let off = u16::from_le_bytes(src.get(i..i + 2)?.try_into().ok()?) as usize;
                i += 2;
                ((tag >> 2) as usize + 1, off)
            }
            _ => {
                let off = u32::from_le_bytes(src.get(i..i + 4)?.try_into().ok()?) as usize;
                i += 4;
                ((tag >> 2) as usize + 1, off)
            }
        };
        if off == 0 || off > out.len() {
            return None;
        }
        // Byte by byte: a copy may overlap its own output.
        for _ in 0..len {
            out.push(out[out.len() - off]);
        }
    }
    Some(out)
}

/// The `{...}` starting at `start`, braces and brackets balanced.
fn balanced(text: &[u8], start: usize) -> Option<&[u8]> {
    let mut depth = 0i32;
    for (i, c) in text.iter().enumerate().skip(start) {
        match c {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&text[start..=i]);
                }
            }
            _ => {}
        }
    }
    None
}

/// The `{...}` around `pos`, braces and brackets balanced.
fn enclosing_object(text: &[u8], pos: usize) -> Option<&[u8]> {
    let mut depth = 0i32;
    let mut start = None;
    for i in (0..pos).rev() {
        match text[i] {
            b'}' | b']' => depth += 1,
            b'[' => depth -= 1,
            b'{' if depth == 0 => {
                start = Some(i);
                break;
            }
            b'{' => depth -= 1,
            _ => {}
        }
    }
    balanced(text, start?)
}

enum Key {
    Mod(&'static str),
    Main(String),
}

/// Windows virtual-key code to the name `os::send_shortcut` reads.
fn key_name(vk: u16) -> Option<Key> {
    Some(match vk {
        0x10 | 0xA0 | 0xA1 => Key::Mod("Shift"),
        0x11 | 0xA2 | 0xA3 => Key::Mod("Ctrl"),
        0x12 | 0xA4 | 0xA5 => Key::Mod("Alt"),
        0x5B | 0x5C => Key::Mod("Super"),
        0x30..=0x39 | 0x41..=0x5A => Key::Main((vk as u8 as char).to_string()),
        0x70..=0x87 => Key::Main(format!("F{}", vk - 0x6F)),
        0x60..=0x69 => Key::Main(format!("Numpad{}", vk - 0x60)),
        _ => Key::Main(
            match vk {
                0x20 => "Space",
                0x0D => "Enter",
                0x09 => "Tab",
                0xC0 => "Backquote",
                0xBD => "Minus",
                0xBB => "Equal",
                0xDB => "BracketLeft",
                0xDD => "BracketRight",
                0xDC => "Backslash",
                0xBA => "Semicolon",
                0xDE => "Quote",
                0xBC => "Comma",
                0xBE => "Period",
                0xBF => "Slash",
                0x2D => "Insert",
                0x24 => "Home",
                0x23 => "End",
                0x21 => "PageUp",
                0x22 => "PageDown",
                0x26 => "ArrowUp",
                0x28 => "ArrowDown",
                0x25 => "ArrowLeft",
                0x27 => "ArrowRight",
                0x13 => "Pause",
                0x91 => "ScrollLock",
                0x14 => "CapsLock",
                _ => return None,
            }
            .into(),
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::{from_storage, snappy};

    #[test]
    fn reads_latest_discord_toggle_mute() {
        let old = r#"{"_state":{"1":{"id":"1","action":"TOGGLE_MUTE","shortcut":[[0,120,"0:0"]],"enabled":true}}}"#;
        let new = r#"{"_state":{"0":{"id":"0","action":"PUSH_TO_TALK","shortcut":[[0,192]],"enabled":true},"1":{"id":"1","action":"TOGGLE_MUTE","shortcut":[[0,162,"0:0"],[0,160,"0:0"],[0,77,"0:0"]],"managed":false,"enabled":true,"params":{}}}}"#;
        let bytes = [b"_https://discord.com\x00\x01keybinds\x01".as_slice(), old.as_bytes(), b"\x01keybinds\x01", new.as_bytes()].concat();
        assert_eq!(from_storage(&bytes), Some(Some("Ctrl+Shift+M".into())));
    }

    #[test]
    fn utf16_mouse_disabled_and_removed() {
        let utf16: Vec<u8> = r#"keybinds{"a":{"action":"TOGGLE_MUTE","shortcut":[[0,164],[0,119]],"enabled":true}}"#.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
        assert_eq!(from_storage(&utf16), Some(Some("Alt+F8".into())));
        assert_eq!(from_storage(br#"keybinds{"a":{"action":"TOGGLE_MUTE","shortcut":[[1,4]],"enabled":true}}"#), Some(None));
        assert_eq!(from_storage(br#"keybinds{"a":{"action":"TOGGLE_MUTE","shortcut":[[0,119]],"enabled":false}}"#), Some(None));
        assert_eq!(from_storage(br#"keybinds{"a":{"action":"PUSH_TO_TALK","shortcut":[[0,119]]}}"#), Some(None));
        assert_eq!(from_storage(b"nothing"), None);
    }

    #[test]
    fn snappy_literal_and_overlapping_copy() {
        // "abcabcabca": literal "abc", then a 7-byte copy at offset 3.
        assert_eq!(snappy(&[10, 0b0000_1000, b'a', b'b', b'c', 0b0000_1101, 3]).as_deref(), Some(b"abcabcabca".as_slice()));
    }

}
