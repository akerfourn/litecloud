use std::{env, ffi::OsString, io, net::SocketAddr, path::PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub listen_addr: SocketAddr,
    pub web_dir: Option<PathBuf>,
    pub data_dir: PathBuf,
    pub public_url: String,
    pub max_upload_bytes: u64,
}

impl Config {
    pub fn from_env() -> io::Result<Self> {
        let mut config = Self::from_values(
            env::var_os("LITECLOUD_LISTEN"),
            env::var_os("LITECLOUD_WEB_DIR"),
        )?;
        config.data_dir = env::var_os("LITECLOUD_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("data"));
        if config.data_dir.as_os_str().is_empty() {
            return Err(invalid_input("LITECLOUD_DATA_DIR must not be empty"));
        }
        config.public_url = match env::var("LITECLOUD_PUBLIC_URL") {
            Ok(value) => value.trim_end_matches('/').to_owned(),
            Err(env::VarError::NotPresent) if config.web_dir.is_some() => {
                format!("http://{}", config.listen_addr)
            }
            Err(env::VarError::NotPresent) => "http://127.0.0.1:5173".to_owned(),
            Err(_) => return Err(invalid_input("LITECLOUD_PUBLIC_URL must be Unicode")),
        };
        if let Some(value) = env::var_os("LITECLOUD_MAX_UPLOAD_BYTES") {
            config.max_upload_bytes = value
                .to_str()
                .and_then(|value| value.parse().ok())
                .filter(|value| *value > 0)
                .ok_or_else(|| {
                    invalid_input("LITECLOUD_MAX_UPLOAD_BYTES must be a positive integer")
                })?;
        }
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> io::Result<()> {
        if !self.listen_addr.ip().is_loopback() {
            return Err(invalid_input(
                "Le serveur HTTP doit écouter sur loopback ; utilisez un reverse proxy HTTPS pour l'accès distant.",
            ));
        }
        let url = url::Url::parse(&self.public_url)
            .map_err(|_| invalid_input("Invalid LITECLOUD_PUBLIC_URL"))?;
        if !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || url.path() != "/"
        {
            return Err(invalid_input(
                "LITECLOUD_PUBLIC_URL must be an origin without credentials, path, query or fragment",
            ));
        }
        let local = matches!(url.host_str(), Some("127.0.0.1" | "[::1]" | "localhost"));
        if url.scheme() != "https"
            && !(url.scheme() == "http" && local && self.listen_addr.ip().is_loopback())
        {
            return Err(invalid_input(
                "HTTPS is required except for development on loopback",
            ));
        }
        Ok(())
    }

    fn from_values(listen_addr: Option<OsString>, web_dir: Option<OsString>) -> io::Result<Self> {
        let listen_addr = match listen_addr {
            Some(value) => value
                .into_string()
                .map_err(|_| invalid_input("LITECLOUD_LISTEN must contain valid Unicode"))?,
            None => "127.0.0.1:8080".to_owned(),
        };
        let listen_addr = listen_addr
            .parse()
            .map_err(|_| invalid_input("LITECLOUD_LISTEN must be an IP address and port"))?;

        let web_dir = match web_dir {
            Some(path) if path.is_empty() => {
                return Err(invalid_input("LITECLOUD_WEB_DIR must not be empty"));
            }
            Some(path) => Some(PathBuf::from(path)),
            None => None,
        };

        Ok(Self {
            listen_addr,
            web_dir,
            data_dir: PathBuf::from("data"),
            public_url: "http://127.0.0.1:5173".to_owned(),
            max_upload_bytes: 1 << 30,
        })
    }
}

fn invalid_input(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

#[cfg(test)]
mod tests {
    use super::Config;
    use std::{ffi::OsString, io::ErrorKind, path::PathBuf};

    #[test]
    fn test_config_should_listen_on_loopback_when_no_values_are_provided() {
        let config = Config::from_values(None, None).expect("default config should be valid");

        assert_eq!(config.listen_addr.to_string(), "127.0.0.1:8080");
        assert_eq!(config.web_dir, None);
    }

    #[test]
    fn test_config_should_use_explicit_values_when_provided() {
        let config = Config::from_values(
            Some(OsString::from("[::1]:9090")),
            Some(OsString::from("frontend/dist")),
        )
        .expect("explicit config should be valid");

        assert_eq!(config.listen_addr.to_string(), "[::1]:9090");
        assert_eq!(config.web_dir, Some(PathBuf::from("frontend/dist")));
    }

    #[test]
    fn test_config_should_reject_invalid_listen_address_when_provided() {
        let error = Config::from_values(Some(OsString::from("localhost")), None)
            .expect_err("an IP address and port are required");

        assert_eq!(error.kind(), ErrorKind::InvalidInput);
        assert_eq!(
            error.to_string(),
            "LITECLOUD_LISTEN must be an IP address and port"
        );
    }

    #[test]
    fn test_config_should_reject_empty_web_directory_when_provided() {
        let error = Config::from_values(None, Some(OsString::new()))
            .expect_err("an empty path must not serve the working directory");

        assert_eq!(error.kind(), ErrorKind::InvalidInput);
        assert_eq!(error.to_string(), "LITECLOUD_WEB_DIR must not be empty");
    }
}
