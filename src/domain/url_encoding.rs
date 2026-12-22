//! Turns text into the query of a web address.

pub fn percent_encode_query(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len() * 2);
    for byte in text.bytes() {
        match byte {
            b' ' => encoded.push('+'),
            _ if is_unreserved(byte) => encoded.push(char::from(byte)),
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

/// The longest beginning of `text` that fits into an encoded query.
pub fn truncate_to_encoded_length(text: &str, maximum_length: usize) -> &str {
    let mut encoded_length = 0;
    for (index, character) in text.char_indices() {
        let mut buffer = [0; 4];
        encoded_length += percent_encode_query(character.encode_utf8(&mut buffer)).len();
        if encoded_length > maximum_length {
            return &text[..index];
        }
    }
    text
}

const fn is_unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_with_a_meaning_in_addresses_is_encoded() {
        assert_eq!(percent_encode_query("a-b c&d=1+1\r\nş"), "a-b+c%26d%3D1%2B1%0D%0A%C5%9F");
    }

    #[test]
    fn long_text_is_cut_between_characters() {
        assert_eq!(truncate_to_encoded_length("aşb", 8), "aşb");
        assert_eq!(truncate_to_encoded_length("aşb", 7), "aş");
        assert_eq!(truncate_to_encoded_length("aşb", 6), "a");
    }
}
