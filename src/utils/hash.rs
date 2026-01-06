use sha2::{Digest, Sha256};
use std::fmt::Write;

pub fn normalize_line(line: &str) -> String {
    line.trim().to_string()
}

pub fn hash_line(line: &str) -> String {
    let normalized = normalize_line(line);
    hash_normalized(&normalized)
}

pub fn hash_normalized(normalized: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(normalized.as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        let _ = write!(&mut hex, "{:02x}", byte);
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_trims() {
        assert_eq!(normalize_line("  abc  "), "abc");
    }

    #[test]
    fn hash_is_deterministic() {
        let first = hash_line("hello");
        let second = hash_line("hello");
        assert_eq!(first, second);
    }
}
