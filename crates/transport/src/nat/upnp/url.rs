use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Url {
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl Url {
    pub fn parse(text: &str) -> Result<Url, String> {
        let rest = text
            .trim()
            .strip_prefix("http://")
            .ok_or_else(|| format!("not an http URL: {text}"))?;
        let (authority, path) = match rest.find('/') {
            Some(index) => (&rest[..index], &rest[index..]),
            None => (rest, "/"),
        };
        let invalid_port = |_| format!("invalid port in {text}");
        let (host, port) = if let Some(end) = authority.strip_prefix('[').and_then(|a| a.find(']'))
        {
            let host = &authority[1..=end];
            let port = authority[end + 2..]
                .strip_prefix(':')
                .map(str::parse)
                .transpose()
                .map_err(invalid_port)?;
            (host.to_owned(), port.unwrap_or(80))
        } else {
            match authority.rsplit_once(':') {
                Some((host, port)) => (host.to_owned(), port.parse().map_err(invalid_port)?),
                None => (authority.to_owned(), 80),
            }
        };
        if host.is_empty() {
            return Err(format!("URL without host: {text}"));
        }
        Ok(Url {
            host,
            port,
            path: path.to_owned(),
        })
    }

    pub fn authority(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    pub fn join(&self, reference: &str) -> Result<Url, String> {
        let reference = reference.trim();
        if reference.starts_with("http://") {
            return Url::parse(reference);
        }
        let path = if reference.starts_with('/') {
            reference.to_owned()
        } else {
            let base = match self.path.rfind('/') {
                Some(index) => &self.path[..=index],
                None => "/",
            };
            format!("{base}{reference}")
        };
        Ok(Url {
            host: self.host.clone(),
            port: self.port,
            path,
        })
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "http://{}:{}{}", self.host, self.port, self.path)
    }
}
