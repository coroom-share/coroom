pub fn validate_username(username: &str) -> Result<String, &'static str> {
    let username = username.trim();
    if !(3..=32).contains(&username.chars().count()) {
        return Err("the username must have between 3 and 32 characters");
    }
    if !username
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return Err("the username only allows letters, digits, \".\", \"-\" and \"_\"");
    }
    Ok(username.to_owned())
}

pub fn validate_display_name(name: &str) -> Result<String, &'static str> {
    let name = name.trim();
    if !(1..=64).contains(&name.chars().count()) {
        return Err("the display name must have between 1 and 64 characters");
    }
    if name.chars().any(char::is_control) {
        return Err("the display name cannot contain control characters");
    }
    Ok(name.to_owned())
}

pub fn clean_device_name(name: Option<&str>) -> String {
    let name: String = name
        .unwrap_or_default()
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect();
    if name.is_empty() {
        "device".to_owned()
    } else {
        name
    }
}
