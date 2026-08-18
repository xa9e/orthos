fn sha256_text(text: &str) -> String {
    use sha2::Digest as _;

    format!("{:x}", sha2::Sha256::digest(text.as_bytes()))
}
