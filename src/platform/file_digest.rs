//! SHA-256 through the cryptography of Windows.

use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};

const SHA256_LENGTH: usize = 32;

/// Returns lowercase hexadecimal digits.
pub fn sha256_hex(contents: &[u8]) -> Option<String> {
    let mut digest = [0u8; SHA256_LENGTH];
    let status = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, contents, &mut digest) };
    status
        .is_ok()
        .then(|| digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_published_example() {
        assert_eq!(
            sha256_hex(b"abc").as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
    }
}
