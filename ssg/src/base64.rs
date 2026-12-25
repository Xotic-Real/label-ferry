//! Base64, for the parts of the tool that are carried inside other files.

const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Bytes as base64 with its padding, on one line.
pub fn encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() / 3 * 4 + 4);
    let mut i = 0;
    while i < bytes.len() {
        let mut group: u32 = 0;
        let mut have = 0;
        while have < 3 {
            group <<= 8;
            if i + have < bytes.len() {
                group |= bytes[i + have] as u32;
            }
            have += 1;
        }
        let left = bytes.len() - i;
        let mut digit = 0;
        while digit < 4 {
            if digit <= left {
                out.push(DIGITS[((group >> (18 - 6 * digit as u32)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
            digit += 1;
        }
        i += 3;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_the_examples_of_rfc_4648() {
        for (bytes, text) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("fooba", "Zm9vYmE="), ("foobar", "Zm9vYmFy")] {
            assert_eq!(encode(bytes.as_bytes()), text);
        }
        assert_eq!(encode(&[0xff, 0xfe, 0xfd, 0]), "//79AA==");
    }
}
