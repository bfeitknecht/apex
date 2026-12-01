//! Authentication and binding configuration, from the environment.

use std::env;
use std::error::Error;

use russh::keys::PublicKey;

pub struct Settings {
    pub user: String,
    pub public: bool,
    pub keys: Vec<PublicKey>,
    pub listen: String,
}

impl Settings {
    pub fn from_env() -> Result<Self, Box<dyn Error>> {
        let public = match env::var("APEX_SSH_PUBLIC") {
            Ok(value) if value == "1" => true,
            Ok(value) if value == "0" => false,
            Ok(_) => return Err("APEX_SSH_PUBLIC must be 1 (public) or 0 (key-only)".into()),
            Err(env::VarError::NotPresent) if env::var_os("APEX_SSH_AUTHORIZED_KEYS").is_some() => {
                return Err(
                    "An authorized-key file does not restrict public mode. Set APEX_SSH_PUBLIC=0 for key-only access (or 1 for public)."
                        .into(),
                )
            }
            Err(env::VarError::NotPresent) => true,
            Err(error) => return Err(error.into()),
        };

        let keys = match env::var("APEX_SSH_AUTHORIZED_KEYS") {
            Ok(path) => parse_keys(&std::fs::read_to_string(path)?)?,
            Err(_) => Vec::new(),
        };
        if !public && keys.is_empty() {
            return Err("Key-only mode requires APEX_SSH_AUTHORIZED_KEYS".into());
        }

        Ok(Self {
            user: env::var("APEX_SSH_USER").unwrap_or_else(|_| "apex".to_string()),
            public,
            keys,
            listen: env::var("APEX_SSH_LISTEN").unwrap_or_else(|_| "0.0.0.0:2222".to_string()),
        })
    }

    /// Whether `user` may log in with `key`.
    pub fn allows(&self, user: &str, key: &PublicKey) -> bool {
        self.public
            || (user == self.user && self.keys.iter().any(|k| k.key_data() == key.key_data()))
    }
}

/// One OpenSSH public key per line. Blank lines and `#` comments are skipped.
fn parse_keys(text: &str) -> Result<Vec<PublicKey>, String> {
    text.lines()
        .map(str::trim)
        .enumerate()
        .filter(|(_, line)| !line.is_empty() && !line.starts_with('#'))
        .map(|(index, line)| {
            PublicKey::from_openssh(line).map_err(|error| {
                format!(
                    "authorized key line {}: {error}; key options are not supported",
                    index + 1
                )
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str =
        "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIDvXvb0bwWgGKb0hPZJc175bZl55JOLFYRccG816fqv5";
    const OTHER: &str =
        "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIM/scmOdlDKKYV1fuolDeBxi0Pg1TmLDiO6QNX0WxtVw";

    fn settings(public: bool) -> Settings {
        Settings {
            user: "apex".to_string(),
            public,
            keys: parse_keys(KEY).unwrap(),
            listen: String::new(),
        }
    }

    #[test]
    fn comments_are_skipped_and_errors_name_the_line() {
        let keys = parse_keys(&format!("# me\n\n  {KEY}\n")).unwrap();
        assert_eq!(keys.len(), 1);
        let error = parse_keys("# me\nnot a key").unwrap_err();
        assert!(error.starts_with("authorized key line 2:"), "{error}");
    }

    #[test]
    fn key_only_mode_checks_the_user_and_the_key() {
        let (key, other) = (
            PublicKey::from_openssh(KEY).unwrap(),
            PublicKey::from_openssh(OTHER).unwrap(),
        );
        assert!(settings(false).allows("apex", &key));
        assert!(!settings(false).allows("tree", &key));
        assert!(!settings(false).allows("apex", &other));
        assert!(settings(true).allows("tree", &other));
    }
}
