use sha2::{Digest, Sha256};

pub fn sha256_hex(bytes: impl AsRef<[u8]>) -> String {
    Sha256::digest(bytes.as_ref())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Stable opaque ID derived from content, e.g. `pv_3f2a…` (20 hex digits).
pub fn opaque_id(prefix: &str, parts: &[&str]) -> String {
    let digest = sha256_hex(parts.join("\u{1f}"));

    format!("{prefix}_{}", &digest[..20])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_are_lowercase_sha256() {
        assert_eq!(
            sha256_hex("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn opaque_ids_are_stable_and_separator_safe() {
        assert_eq!(opaque_id("pv", &["a", "bc"]), opaque_id("pv", &["a", "bc"]));
        assert_ne!(opaque_id("pv", &["a", "bc"]), opaque_id("pv", &["ab", "c"]));
        assert_eq!(opaque_id("pv", &["x"]).len(), 23);
    }
}
