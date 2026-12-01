use coroom_desktop::ui::screens::login::{fingerprint_lines, grouped_fingerprint, normalize_url};

#[test]
fn urls_are_normalized_and_fingerprints_grouped() {
    assert_eq!(
        normalize_url(" coroom.example.com/ ").as_deref(),
        Ok("https://coroom.example.com")
    );
    assert_eq!(
        normalize_url("https://coroom.example.com:4433").as_deref(),
        Ok("https://coroom.example.com:4433")
    );
    assert!(normalize_url("").is_err_and(|e| e.contains("Enter the server")));
    assert!(normalize_url("http://coroom.example.com").is_err_and(|e| e.contains("https")));
    assert_eq!(
        grouped_fingerprint("abcdef0123"),
        "ABCD EF01 23",
        "fingerprint in groups of four"
    );
    assert_eq!(grouped_fingerprint("ab:cd:ef"), "ABCD EF");
    let lines = fingerprint_lines(&"9c4e".repeat(16));
    assert_eq!(lines.len(), 2);
    assert!(lines.iter().all(|line| line == &["9C4E"; 8].join(" ")));
}
