use super::*;

pub(crate) fn prompt_line(prompt: &str) -> Result<String, String> {
    eprint!("{prompt}");
    let _ = std::io::stderr().flush();
    let mut line = String::new();
    let read = std::io::stdin()
        .lock()
        .read_line(&mut line)
        .map_err(|err| format!("could not read the console: {err}"))?;
    if read == 0 {
        return Err("the input closed too early".to_owned());
    }
    Ok(line.trim_end_matches(['\r', '\n']).to_owned())
}

pub(crate) fn prompt_password(prompt: &str, from_stdin: bool) -> Result<String, String> {
    if from_stdin {
        let mut line = String::new();
        std::io::stdin()
            .lock()
            .read_line(&mut line)
            .map_err(|err| format!("could not read the password: {err}"))?;
        return Ok(line.trim_end_matches(['\r', '\n']).to_owned());
    }
    rpassword::prompt_password(prompt).map_err(|err| {
        format!("could not read the password (no terminal? use --password-stdin): {err}")
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LoginOptions {
    pub account: AccountOptions,
    pub invitation: Option<String>,
    pub user: Option<String>,
    pub display_name: Option<String>,
    pub password_stdin: bool,
    pub device_name: Option<String>,
}

pub fn login(options: &LoginOptions) -> Result<String, String> {
    let account = &options.account;
    let server = account.store().server(account.server.as_deref())?;
    let (username, password, display_name) = if options.invitation.is_some() {
        eprintln!("New account on {server} with the invitation code.");
        let username = match &options.user {
            Some(user) => user.clone(),
            None => prompt_line("New user name (letters, digits, '.', '-', '_'): ")?,
        };
        let display_name = match &options.display_name {
            Some(name) => Some(name.clone()),
            None if options.password_stdin => None,
            None => Some(prompt_line("Display name (Enter = the user name): ")?)
                .filter(|name| !name.trim().is_empty()),
        };
        let password = prompt_password(
            "Password (at least 12 characters): ",
            options.password_stdin,
        )?;
        if !options.password_stdin {
            let again = prompt_password("Repeat it: ", false)?;
            if again != password {
                return Err("the passwords do not match".to_owned());
            }
        }
        (username, password, display_name)
    } else {
        let username = match &options.user {
            Some(user) => user.clone(),
            None => prompt_line("User name: ")?,
        };
        let password = prompt_password("Password: ", options.password_stdin)?;
        (username, password, None)
    };
    let device = options.device_name.clone().unwrap_or_else(device_name);
    let invitation = options
        .invitation
        .as_deref()
        .map(|code| (code, display_name.as_deref()));
    let signed = sign_in(account, &username, &password, &device, invitation)
        .map_err(|err| err.to_string())?;
    if options.invitation.is_some() {
        eprintln!("Account '{}' created.", signed.credentials.username);
    }
    Ok(format!(
        "Signed in as {} ({}) on {server}.\n  Device '{device}', identity {} in {}.\n  Credentials in {}.",
        signed.credentials.username,
        signed.credentials.display_name,
        signed.fingerprint,
        signed.place,
        signed.saved
    ))
}

pub fn logout(options: &AccountOptions) -> Result<String, String> {
    shared::logout(&options.store(), &options.server_options())
}

pub(crate) fn human_bytes(bytes: u64) -> String {
    let value = bytes as f64;
    if value >= 1e9 {
        format!("{:.2} GB", value / 1e9)
    } else if value >= 1e6 {
        format!("{:.1} MB", value / 1e6)
    } else if value >= 1e3 {
        format!("{:.1} kB", value / 1e3)
    } else {
        format!("{bytes} B")
    }
}

pub fn whoami(options: &AccountOptions) -> Result<String, String> {
    let session = session(options)?;
    let api = session.api()?;
    let runtime = runtime()?;
    let me = runtime.block_on(api.me()).map_err(api_error)?;
    let usage = runtime.block_on(api.usage()).map_err(api_error)?;
    let mut out = format!(
        "{} ({}){} in {}",
        me.user.username,
        me.user.display_name,
        if me.user.is_admin {
            ", administrador"
        } else {
            ""
        },
        session.credentials.server
    );
    if let Some(device) = &me.device {
        out.push_str(&format!(
            "\n  Device '{}', fingerprint {}",
            device.name, device.fingerprint
        ));
    }
    let quota = match usage.quota_bytes {
        Some(quota) => format!(" of {}", human_bytes(quota)),
        None => " (no limit)".to_owned(),
    };
    out.push_str(&format!(
        "\n  Relay on {}: {}{quota}{}",
        usage.month,
        human_bytes(usage.bytes),
        if usage.relay_enabled {
            ""
        } else {
            " · the server has no relay"
        }
    ));
    Ok(out)
}
