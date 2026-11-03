use std::{env, ffi::OsString, io, net::SocketAddr, path::PathBuf};

#[derive(Debug, PartialEq, Eq)]
pub struct Config {
    pub listen_addr: SocketAddr,
    pub web_dir: Option<PathBuf>,
}

impl Config {
    pub fn from_env() -> io::Result<Self> {
        Self::from_values(
            env::var_os("LITECLOUD_LISTEN"),
            env::var_os("LITECLOUD_WEB_DIR"),
        )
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
