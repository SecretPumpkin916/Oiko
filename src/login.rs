use crate::readconfig::{readconfig, UserConfig};
use std::io::{self, Write};

// 纯逻辑：校验输入凭据是否匹配配置；从 login 中抽出以便测试
fn credentials_match(input_name: &str, input_pwd: &str, config: &UserConfig) -> bool {
    input_name == config.user.name && input_pwd == config.user.password
}

pub fn login() {
    let config = match readconfig() {
        Ok(cfg) => cfg,
        Err(e) => {
            println!("Failed to read config: {}", e);
            return; 
        }
    };

    loop {
        print!("Enter username: ");
        io::stdout().flush().unwrap(); 
        let mut input_name = String::new();
        io::stdin().read_line(&mut input_name).unwrap();
        let input_name = input_name.trim(); 

        print!("Enter password: ");
        io::stdout().flush().unwrap();
        let mut input_pwd = String::new();
        io::stdin().read_line(&mut input_pwd).unwrap();
        let input_pwd = input_pwd.trim();

        if credentials_match(input_name, input_pwd, &config) {
            println!("Login successful! Welcome, {}!\n", input_name);
            break;
        } else {
            println!("Invalid credentials. Please try again.\n");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::readconfig::User;

    fn sample_config() -> UserConfig {
        UserConfig {
            user: User {
                name: "SecretPumpkin".to_string(),
                password: "1683".to_string(),
            },
        }
    }

    #[test]
    fn correct_credentials_match() {
        let cfg = sample_config();
        assert!(credentials_match("SecretPumpkin", "1683", &cfg));
    }

    #[test]
    fn wrong_password_does_not_match() {
        let cfg = sample_config();
        assert!(!credentials_match("SecretPumpkin", "wrong", &cfg));
    }

    #[test]
    fn wrong_username_does_not_match() {
        let cfg = sample_config();
        assert!(!credentials_match("someone-else", "1683", &cfg));
    }

    #[test]
    fn credentials_are_case_sensitive() {
        let cfg = sample_config();
        assert!(!credentials_match("secretpumpkin", "1683", &cfg));
    }
}