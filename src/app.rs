use std::io::{self, Write};
use std::path::PathBuf;
use crate::ipfs;
use crate::catalog::{Catalog, Project};

// 命令处理后的动作：继续循环或退出
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Continue,
    Exit,
}

// 外部依赖集合，生产代码用默认值，测试注入临时路径和 mock server
pub(crate) struct AppDeps {
    pub ipfs_base: String,
    pub catalog_path: PathBuf,
    // publish 命令原本要从 stdin 读 CID；测试时直接注入
    pub publish_cid: Option<String>,
    // 读取一行的函数；生产用 stdin，测试用预设值，覆盖 CID 输入分支
    pub read_line: fn() -> String,
}

fn stdin_line() -> String {
    let mut line = String::new();
    io::stdin().read_line(&mut line).unwrap();
    line
}

impl Default for AppDeps {
    fn default() -> Self {
        AppDeps {
            ipfs_base: "http://localhost:5001".to_string(),
            catalog_path: PathBuf::from("oiko_catalog.json"),
            publish_cid: None,
            read_line: stdin_line,
        }
    }
}

pub fn print_banner() {
    let orange_bold = "\x1b[1m\x1b[38;5;208m";
    let reset = "\x1b[0m";

    println!("{orange_bold}");
    println!("  ██████╗ ██╗██╗  ██╗ ██████╗ ");
    println!(" ██╔═══██╗██║██║ ██╔╝██╔═══██╗");
    println!(" ██║   ██║██║█████╔╝ ██║   ██║");
    println!(" ██║   ██║██║██╔═██╗ ██║   ██║");
    println!(" ╚██████╔╝██║██║  ██╗╚██████╔╝");
    println!("  ╚═════╝ ╚═╝╚═╝  ╚═╝ ╚═════╝   ");
    println!("{reset}");
    println!("Welcome to Oiko! 🎃\n");
}

// 处理单条命令；所有外部依赖通过 deps 注入，因此可单元测试
pub(crate) async fn handle_command(input: &str, deps: &AppDeps) -> Action {
    match input {
        "help" => {
            println!("Available commands:");
            println!("  upload <file_path>              - Upload a file to IPFS");
            println!("  download <cid> <output_path>    - Download a file from IPFS");
            println!("  publish <name> <ver> <desc>     - Publish a project to catalog");
            println!("  list                            - List all available projects");
            println!("  pull <name>                     - Download a project by name");
            println!("  unpublish <name>                - Remove a project from catalog");
            println!("  clear                           - Clear the screen");
            println!("  exit                            - Exit the application");
        }
        "exit" => {
            println!("Goodbye!");
            return Action::Exit;
        }
        "clear" => {
            print!("\x1B[2J\x1B[1;1H");
            io::stdout().flush().unwrap();
        }
        "" => {}

        // Handle upload command
        cmd if cmd.starts_with("upload ") => {
            let path = cmd.strip_prefix("upload ").unwrap().trim();
            println!("Uploading {} to IPFS...", path);

            match ipfs::upload_to_ipfs_at(&deps.ipfs_base, path).await {
                Ok(cid) => {
                    ipfs::pin_file_at(&deps.ipfs_base, &cid).await.ok();
                }
                Err(e) => println!("Upload failed: {}", e),
            }
        }

        // Handle download command
        cmd if cmd.starts_with("download ") => {
            let parts: Vec<&str> = cmd.strip_prefix("download ").unwrap().trim().splitn(2, ' ').collect();
            if parts.len() != 2 {
                println!("Usage: download <cid> <output_path>");
            } else {
                let cid = parts[0];
                let output_path = parts[1];

                println!("Downloading {} from IPFS...", cid);
                match ipfs::download_from_ipfs_at(&deps.ipfs_base, cid, output_path).await {
                    Ok(()) => println!("Done!"),
                    Err(e) => println!("Download failed: {}", e),
                }
            }
        }

        // Publish a project to the catalog
        cmd if cmd.starts_with("publish ") => {
            let parts: Vec<&str> = cmd.strip_prefix("publish ").unwrap().trim().splitn(3, ' ').collect();
            if parts.len() != 3 {
                println!("Usage: publish <name> <version> <description>");
                println!("Example: publish oiko 1.0.0 A decentralized CLI tool");
            } else {
                let cid = match &deps.publish_cid {
                    Some(c) => c.clone(),
                    None => {
                        println!("Please upload the project files first, then provide the CID.");
                        print!("Enter IPFS CID: ");
                        io::stdout().flush().unwrap();
                        (deps.read_line)().trim().to_string()
                    }
                };

                let mut catalog = Catalog::load_from(deps.catalog_path.clone());
                let project = Project {
                    name: parts[0].to_string(),
                    version: parts[1].to_string(),
                    description: parts[2].to_string(),
                    cid,
                    author: "SecretPumpkin".to_string(),
                };

                match catalog.add_project(project) {
                    Ok(()) => println!("Project published successfully!"),
                    Err(e) => println!("Publish failed: {}", e),
                }
            }
        }

        // List all available projects
        "list" => {
            let catalog = Catalog::load_from(deps.catalog_path.clone());
            if catalog.projects.is_empty() {
                println!("No projects found in the catalog.");
            } else {
                println!("{:<15} {:<10} {:<45} {}", "NAME", "VERSION", "CID", "DESCRIPTION");
                println!("-------------------------------------------------------------------------------------");
                for p in catalog.projects {
                    println!("{:<15} {:<10} {:<45} {}", p.name, p.version, p.cid, p.description);
                }
            }
        }

        // Pull (Install) a project by name
        cmd if cmd.starts_with("pull ") => {
            let name = cmd.strip_prefix("pull ").unwrap().trim();
            let catalog = Catalog::load_from(deps.catalog_path.clone());

            if let Some(project) = catalog.projects.iter().find(|p| p.name == name) {
                println!("Pulling {} v{} from IPFS...", project.name, project.version);
                let output_path = format!("./{}", project.name);

                match ipfs::download_from_ipfs_at(&deps.ipfs_base, &project.cid, &output_path).await {
                    Ok(()) => println!("Successfully installed {}!", project.name),
                    Err(e) => println!("Failed to pull project: {}", e),
                }
            } else {
                println!("Project '{}' not found. Type 'list' to see available projects.", name);
            }
        }

        // Unpublish a project
        cmd if cmd.starts_with("unpublish ") => {
            let name = cmd.strip_prefix("unpublish ").unwrap().trim();
            let mut catalog = Catalog::load_from(deps.catalog_path.clone());

            match catalog.remove_project(name) {
                Ok(()) => println!("Project '{}' has been unpublished.", name),
                Err(e) => println!("Unpublish failed: {}", e),
            }
        }

        _ => println!("Unknown command: '{}'. Type 'help' for a list of commands.", input),
    }

    Action::Continue
}

// 用输入迭代器驱动主循环；app() 从 stdin 惰性喂入，测试传预设序列
pub(crate) async fn run_app_loop<I>(inputs: I, deps: &AppDeps)
where
    I: Iterator<Item = String>,
{
    print_banner();
    for line in inputs {
        if handle_command(line.trim(), deps).await == Action::Exit {
            break;
        }
    }
}

// 从任意 BufRead 惰性读行并打印提示符；stdin 和测试注入共用同一逻辑
pub(crate) fn prompted_lines<R: io::BufRead>(reader: R) -> impl Iterator<Item = String> {
    let mut reader = reader;
    std::iter::from_fn(move || {
        print!("Oiko > ");
        io::stdout().flush().unwrap();
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) => None, // EOF：退出循环（原实现在此会空转，这里修正）
            Ok(_) => Some(line),
            Err(_) => None,
        }
    })
}

pub async fn app() {
    let deps = AppDeps::default();
    let inputs = prompted_lines(io::stdin().lock());
    run_app_loop(inputs, &deps).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_path(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("oiko_app_{}_{}_{}", tag, std::process::id(), n))
    }

    fn deps_with(ipfs_base: &str, catalog_path: PathBuf) -> AppDeps {
        AppDeps {
            ipfs_base: ipfs_base.to_string(),
            catalog_path,
            publish_cid: None,
            read_line: stdin_line,
        }
    }

    fn fake_cid_reader() -> String {
        "QmFromStdin\n".to_string()
    }

    // 处理 N 次请求的 mock，每次返回相同响应；返回 base URL 和 server 句柄
    async fn spawn_mock_n(status_line: &str, body: &str, n: usize) -> (String, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let response = format!(
            "HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            status_line,
            body.as_bytes().len(),
            body
        );
        let handle = tokio::spawn(async move {
            for _ in 0..n {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut buf = [0u8; 8192];
                let _ = socket.read(&mut buf).await.unwrap();
                socket.write_all(response.as_bytes()).await.unwrap();
                let _ = socket.flush().await;
            }
        });
        (format!("http://{}", addr), handle)
    }

    #[tokio::test]
    async fn help_prints_and_continues() {
        let deps = deps_with("http://127.0.0.1:1", temp_path("help"));
        assert_eq!(handle_command("help", &deps).await, Action::Continue);
    }

    #[tokio::test]
    async fn exit_returns_exit_action() {
        let deps = deps_with("http://127.0.0.1:1", temp_path("exit"));
        assert_eq!(handle_command("exit", &deps).await, Action::Exit);
    }

    #[tokio::test]
    async fn clear_prints_and_continues() {
        let deps = deps_with("http://127.0.0.1:1", temp_path("clear"));
        assert_eq!(handle_command("clear", &deps).await, Action::Continue);
    }

    #[tokio::test]
    async fn empty_input_continues() {
        let deps = deps_with("http://127.0.0.1:1", temp_path("empty"));
        assert_eq!(handle_command("", &deps).await, Action::Continue);
    }

    #[tokio::test]
    async fn unknown_command_continues() {
        let deps = deps_with("http://127.0.0.1:1", temp_path("unknown"));
        assert_eq!(handle_command("nonsense", &deps).await, Action::Continue);
    }

    #[tokio::test]
    async fn upload_command_happy_path_pins_file() {
        let file = temp_path("upload_src");
        std::fs::write(&file, "payload").unwrap();
        // upload 会发两次请求：add 拿 CID，然后 pin
        let (base, server) = spawn_mock_n("200 OK", "{\"Hash\":\"QmCmdCid\"}", 2).await;
        let deps = deps_with(&base, temp_path("upload_cat"));

        let action = handle_command(&format!("upload {}", file.display()), &deps).await;
        assert_eq!(action, Action::Continue);
        server.await.unwrap();
        let _ = std::fs::remove_file(file);
    }

    #[tokio::test]
    async fn upload_command_reports_failure() {
        let file = temp_path("upload_fail_src");
        std::fs::write(&file, "payload").unwrap();
        let (base, server) = spawn_mock_n("500 Internal Server Error", "boom", 1).await;
        let deps = deps_with(&base, temp_path("upload_fail_cat"));

        let action = handle_command(&format!("upload {}", file.display()), &deps).await;
        assert_eq!(action, Action::Continue);
        server.await.unwrap();
        let _ = std::fs::remove_file(file);
    }

    #[tokio::test]
    async fn download_command_success_and_failure() {
        let out = temp_path("dl_out");
        let (base, server) = spawn_mock_n("200 OK", "data", 1).await;
        let deps = deps_with(&base, temp_path("dl_cat"));

        assert_eq!(handle_command(&format!("download QmCid {}", out.display()), &deps).await, Action::Continue);
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "data");
        server.await.unwrap();
        let _ = std::fs::remove_file(out);
    }

    #[tokio::test]
    async fn download_command_with_bad_args_continues() {
        let deps = deps_with("http://127.0.0.1:1", temp_path("dl_bad"));
        assert_eq!(handle_command("download onlyonearg", &deps).await, Action::Continue);
    }

    #[tokio::test]
    async fn download_command_reports_http_error() {
        let out = temp_path("dl_err_out");
        let (base, server) = spawn_mock_n("404 Not Found", "missing", 1).await;
        let deps = deps_with(&base, temp_path("dl_err_cat"));

        assert_eq!(handle_command(&format!("download QmX {}", out.display()), &deps).await, Action::Continue);
        server.await.unwrap();
    }

    #[tokio::test]
    async fn publish_command_adds_to_catalog() {
        let cat = temp_path("publish_cat");
        let mut deps = deps_with("http://127.0.0.1:1", cat.clone());
        deps.publish_cid = Some("QmPublished".to_string());

        assert_eq!(handle_command("publish demo 1.0.0 a demo project", &deps).await, Action::Continue);
        let loaded = Catalog::load_from(cat.clone());
        assert_eq!(loaded.projects.len(), 1);
        assert_eq!(loaded.projects[0].name, "demo");
        assert_eq!(loaded.projects[0].cid, "QmPublished");
        let _ = std::fs::remove_file(cat);
    }

    #[tokio::test]
    async fn publish_command_with_bad_args_continues() {
        let deps = deps_with("http://127.0.0.1:1", temp_path("publish_bad"));
        assert_eq!(handle_command("publish onlyname", &deps).await, Action::Continue);
    }

    #[tokio::test]
    async fn publish_command_reads_cid_from_input() {
        let cat = temp_path("publish_stdin");
        let mut deps = deps_with("http://127.0.0.1:1", cat.clone());
        deps.read_line = fake_cid_reader; // 注入 CID 输入，覆盖 stdin 分支

        assert_eq!(handle_command("publish demo 1.0.0 desc", &deps).await, Action::Continue);
        let loaded = Catalog::load_from(cat.clone());
        assert_eq!(loaded.projects[0].cid, "QmFromStdin");
        let _ = std::fs::remove_file(cat);
    }

    #[tokio::test]
    async fn publish_command_reports_duplicate() {
        let cat = temp_path("publish_dup");
        let mut deps = deps_with("http://127.0.0.1:1", cat.clone());
        deps.publish_cid = Some("QmX".to_string());

        handle_command("publish demo 1.0.0 first", &deps).await;
        assert_eq!(handle_command("publish demo 2.0.0 second", &deps).await, Action::Continue);
        // 重复的没被加进去
        assert_eq!(Catalog::load_from(cat.clone()).projects.len(), 1);
        let _ = std::fs::remove_file(cat);
    }

    #[tokio::test]
    async fn list_command_empty_and_nonempty() {
        let cat = temp_path("list_cat");
        let deps = deps_with("http://127.0.0.1:1", cat.clone());

        assert_eq!(handle_command("list", &deps).await, Action::Continue); // 空目录
        let mut deps2 = deps_with("http://127.0.0.1:1", cat.clone());
        deps2.publish_cid = Some("QmY".to_string());
        handle_command("publish demo 1.0.0 desc", &deps2).await;
        assert_eq!(handle_command("list", &deps).await, Action::Continue); // 非空目录
        let _ = std::fs::remove_file(cat);
    }

    #[tokio::test]
    async fn pull_command_found_and_missing() {
        let cat = temp_path("pull_cat");
        let mut setup = deps_with("http://127.0.0.1:1", cat.clone());
        setup.publish_cid = Some("QmPullCid".to_string());
        handle_command("publish demo 1.0.0 desc", &setup).await;

        let (base, server) = spawn_mock_n("200 OK", "pulled", 1).await;
        let deps = deps_with(&base, cat.clone());
        assert_eq!(handle_command("pull demo", &deps).await, Action::Continue);
        assert_eq!(handle_command("pull ghost", &deps).await, Action::Continue); // 不存在
        server.await.unwrap();
        let _ = std::fs::remove_file(cat);
        let _ = std::fs::remove_file("./demo"); // pull 写到了当前目录
    }

    #[tokio::test]
    async fn pull_command_reports_download_failure() {
        let cat = temp_path("pull_fail_cat");
        let mut setup = deps_with("http://127.0.0.1:1", cat.clone());
        setup.publish_cid = Some("QmBad".to_string());
        handle_command("publish demo 1.0.0 desc", &setup).await;

        let (base, server) = spawn_mock_n("500 Internal Server Error", "boom", 1).await;
        let deps = deps_with(&base, cat.clone());
        assert_eq!(handle_command("pull demo", &deps).await, Action::Continue); // 下载失败分支
        server.await.unwrap();
        let _ = std::fs::remove_file(cat);
        let _ = std::fs::remove_file("./demo");
    }

    #[tokio::test]
    async fn unpublish_command_success_and_missing() {
        let cat = temp_path("unpub_cat");
        let mut setup = deps_with("http://127.0.0.1:1", cat.clone());
        setup.publish_cid = Some("QmZ".to_string());
        handle_command("publish demo 1.0.0 desc", &setup).await;

        let deps = deps_with("http://127.0.0.1:1", cat.clone());
        assert_eq!(handle_command("unpublish demo", &deps).await, Action::Continue);
        assert_eq!(handle_command("unpublish demo", &deps).await, Action::Continue); // 再删一次 → 失败分支
        assert_eq!(Catalog::load_from(cat.clone()).projects.len(), 0);
        let _ = std::fs::remove_file(cat);
    }

    #[test]
    fn banner_prints_without_panic() {
        print_banner();
    }

    #[tokio::test]
    async fn prompted_lines_reads_until_eof() {
        let deps = deps_with("http://127.0.0.1:1", temp_path("prompt"));
        let input = std::io::Cursor::new("help\nlist\nexit\n");
        let lines: Vec<String> = prompted_lines(input).collect();
        assert_eq!(lines.len(), 3); // 读满三行后 EOF 停止
        // 用这些行驱动循环，验证集成
        run_app_loop(lines.into_iter(), &deps).await;
    }

    #[tokio::test]
    async fn app_loop_runs_until_exit() {
        let deps = deps_with("http://127.0.0.1:1", temp_path("loop"));
        let inputs = vec![
            "help".to_string(),
            "list".to_string(),
            "unknown".to_string(),
            "exit".to_string(),
            "should-not-reach".to_string(), // exit 后不再处理
        ];
        run_app_loop(inputs.into_iter(), &deps).await;
    }
}
