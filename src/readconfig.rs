use std::fs;
use std::io;
use serde::Deserialize;

#[derive(Deserialize, Debug)]
pub struct UserConfig { 
    pub user: User,     
}

#[derive(Deserialize, Debug)]
pub struct User {       
    pub name: String,   
    pub password: String, 
}

// 把解析逻辑单独抽出，方便单元测试；行为与原实现完全一致
fn parse_config(contents: &str) -> io::Result<UserConfig> {
    toml::from_str(contents)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

pub fn readconfig() -> io::Result<UserConfig> {
    let contents = fs::read_to_string("config.toml")?;
    parse_config(&contents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_valid_config_returns_expected_fields() {
        let raw = "[user]\nname = \"SecretPumpkin\"\npassword = \"1683\"\n";
        let cfg = parse_config(raw).unwrap();
        assert_eq!(cfg.user.name, "SecretPumpkin");
        assert_eq!(cfg.user.password, "1683");
    }

    #[test]
    fn parse_invalid_toml_returns_invalid_data() {
        let raw = "this is not = valid toml ][";
        let err = parse_config(raw).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn parse_missing_password_returns_error() {
        let raw = "[user]\nname = \"only-a-name\"\n";
        assert!(parse_config(raw).is_err());
    }
}