use crate::readconfig::{readconfig, UserConfig};
use std::io::{self, Write};

fn credentials_match(input_name: &str, input_pwd: &str, config: &UserConfig) -> bool {
    input_name == config.user.name && input_pwd == config.user.password
}

// 一次登录尝试的结果
#[derive(Debug, PartialEq, Eq)]
pub enum LoginResult {
    Success,
    #[allow(dead_code)] // 语义完整：失败重试分支由测试覆盖
    Retry,
}

// 核心登录循环：read 闭包负责读取一行输入，返回 (用户名, 密码)
// 生产传 stdin，测试传预设答案，从而覆盖成功与重试分支
fn login_loop<F>(config: &UserConfig, mut read: F) -> LoginResult
where
    F: FnMut() -> (String, String),
{
    loop {
        let (name, pwd) = read();
        let input_name = name.trim();
        let input_pwd = pwd.trim();

        if credentials_match(input_name, input_pwd, config) {
            println!("Login successful! Welcome, {}!\n", input_name);
            return LoginResult::Success;
        } else {
            println!("Invalid credentials. Please try again.\n");
        }
    }
}

pub fn login() {
    let config = match readconfig() {
        Ok(cfg) => cfg,
        Err(e) => {
            println!("Failed to read config: {}", e);
            return;
        }
    };

    login_loop(&config, || {
        print!("Enter username: ");
        io::stdout().flush().unwrap();
        let mut input_name = String::new();
        io::stdin().read_line(&mut input_name).unwrap();

        print!("Enter password: ");
        io::stdout().flush().unwrap();
        let mut input_pwd = String::new();
        io::stdin().read_line(&mut input_pwd).unwrap();

        (input_name, input_pwd)
    });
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

    #[test]
    fn login_succeeds_on_first_attempt() {
        let cfg = sample_config();
        let answers = [("SecretPumpkin", "1683")];
        let mut i = 0;
        let result = login_loop(&cfg, || {
            let a = answers[i];
            i += 1;
            (a.0.to_string(), a.1.to_string())
        });
        assert_eq!(result, LoginResult::Success);
    }

    #[test]
    fn login_retries_until_correct_credentials() {
        let cfg = sample_config();
        let answers = [
            ("wrong-user", "wrong-pass"),
            ("SecretPumpkin", "bad-pass"),
            ("SecretPumpkin", "1683"),
        ];
        let mut i = 0;
        let result = login_loop(&cfg, || {
            let a = answers[i];
            i += 1;
            (a.0.to_string(), a.1.to_string())
        });
        assert_eq!(result, LoginResult::Success);
        assert_eq!(i, 3); // 三次尝试才成功
    }

    #[test]
    fn login_trims_whitespace_from_input() {
        let cfg = sample_config();
        let answers = [("  SecretPumpkin  ", "  1683  ")];
        let mut i = 0;
        let result = login_loop(&cfg, || {
            let a = answers[i];
            i += 1;
            (a.0.to_string(), a.1.to_string())
        });
        assert_eq!(result, LoginResult::Success);
    }
}