use reqwest::Client;
use std::path::Path;

#[allow(dead_code)] // 公开 API 的默认值，测试与未来调用点保留
const DEFAULT_IPFS_API: &str = "http://localhost:5001";

fn client() -> Client {
    Client::new()
}

#[allow(dead_code)] // 公开 API；app 走可注入的 *_at 版本
pub async fn upload_to_ipfs(file_path: &str) -> Result<String, String> {
    upload_to_ipfs_at(DEFAULT_IPFS_API, file_path).await
}

pub(crate) async fn upload_to_ipfs_at(base: &str, file_path: &str) -> Result<String, String> {
    let url = format!("{}/api/v0/add", base);

    let path = Path::new(file_path);
    if !path.exists() {
        return Err(format!("File not found: {}", file_path));
    }

    let bytes = tokio::fs::read(path)
        .await
        .map_err(|e| format!("Failed to read file: {}", e))?;

    let file_name = path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();


    let form = reqwest::multipart::Form::new()
        .part("file", reqwest::multipart::Part::bytes(bytes).file_name(file_name));


    let resp = client().post(url)
        .multipart(form)
        .send()
        .await
        .map_err(|e| format!("Failed to send request to IPFS: {}", e))?;


    let status = resp.status();
    if !status.is_success() {

        let err_text = resp.text().await.unwrap_or_default();
        return Err(format!("IPFS API error (HTTP {}): {}", status, err_text));
    }


    let text = resp.text()
        .await
        .map_err(|e| format!("Failed to read response text: {}", e))?;
    
    let first_line = text.lines().next().unwrap_or("{}");
    let body_json: serde_json::Value = serde_json::from_str(first_line)
        .map_err(|e| format!("Failed to parse IPFS response: {} | Raw: {}", e, first_line))?;

    let cid = body_json["Hash"]
        .as_str()
        .ok_or(format!("Hash field not found in IPFS response. Raw: {}", first_line))?
        .to_string();

    println!("Upload successful! CID: {}", cid);
    Ok(cid)
}

#[allow(dead_code)] // 公开 API；app 走可注入的 *_at 版本
pub async fn download_from_ipfs(cid: &str, output_path: &str) -> Result<(), String> {
    download_from_ipfs_at(DEFAULT_IPFS_API, cid, output_path).await
}

pub(crate) async fn download_from_ipfs_at(base: &str, cid: &str, output_path: &str) -> Result<(), String> {
    let url = format!("{}/api/v0/cat?arg={}", base, cid);

    let resp = client().get(&url)
        .send()
        .await
        .map_err(|e| format!("Failed to request IPFS node: {}", e))?;


    let status = resp.status();
    if !status.is_success() {
        let err_text = resp.text().await.unwrap_or_default();
        return Err(format!("IPFS download error (HTTP {}): {}", status, err_text));
    }

    let bytes = resp.bytes()
        .await
        .map_err(|e| format!("Failed to read response bytes: {}", e))?;

    tokio::fs::write(output_path, bytes)
        .await
        .map_err(|e| format!("Failed to write file: {}", e))?;

    println!("Download successful! Saved to: {}", output_path);
    Ok(())
}

#[allow(dead_code)] // 公开 API；app 走可注入的 *_at 版本
pub async fn pin_file(cid: &str) -> Result<(), String> {
    pin_file_at(DEFAULT_IPFS_API, cid).await
}

pub(crate) async fn pin_file_at(base: &str, cid: &str) -> Result<(), String> {
    let url = format!("{}/api/v0/pin/add?arg={}", base, cid);

    let resp = client().post(&url)
        .send()
        .await
        .map_err(|e| format!("Failed to request IPFS node: {}", e))?;


    let status = resp.status();
    if !status.is_success() {
        let err_text = resp.text().await.unwrap_or_default();
        return Err(format!("IPFS pin error (HTTP {}): {}", status, err_text));
    }

    println!("File pinned successfully.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_path(tag: &str) -> String {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir()
            .join(format!("oiko_ipfs_{}_{}_{}", tag, std::process::id(), n))
            .to_string_lossy()
            .to_string()
    }

    // 零依赖 mock：临时起一个只处理一次请求的 HTTP 服务，返回预设的状态码和响应体
    async fn spawn_mock(status_line: &str, body: &str) -> (String, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let response = format!(
            "HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            status_line,
            body.as_bytes().len(),
            body
        );
        let handle = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 8192];
            let _ = socket.read(&mut buf).await.unwrap();
            socket.write_all(response.as_bytes()).await.unwrap();
            let _ = socket.flush().await;
        });
        (format!("http://{}", addr), handle)
    }

    // 本地分支：文件不存在，应在发请求前就报错
    #[tokio::test]
    async fn upload_missing_file_returns_error() {
        let missing = temp_path("missing");
        let err = upload_to_ipfs(&missing).await.unwrap_err();
        assert!(err.contains("File not found"), "unexpected error: {}", err);
    }

    #[tokio::test]
    async fn upload_success_returns_cid() {
        let file = temp_path("upload_src");
        std::fs::write(&file, "hello oiko").unwrap();
        let (base, server) = spawn_mock("200 OK", "{\"Hash\":\"QmTestCid123\",\"Name\":\"f\"}").await;

        let cid = upload_to_ipfs_at(&base, &file).await.unwrap();
        assert_eq!(cid, "QmTestCid123");
        server.await.unwrap();
        let _ = std::fs::remove_file(file);
    }

    #[tokio::test]
    async fn upload_http_error_returns_error() {
        let file = temp_path("upload_http_err");
        std::fs::write(&file, "x").unwrap();
        let (base, server) = spawn_mock("500 Internal Server Error", "boom").await;

        let err = upload_to_ipfs_at(&base, &file).await.unwrap_err();
        assert!(err.contains("IPFS API error (HTTP 500"), "unexpected error: {}", err);
        server.await.unwrap();
        let _ = std::fs::remove_file(file);
    }

    #[tokio::test]
    async fn upload_invalid_json_returns_error() {
        let file = temp_path("upload_badjson");
        std::fs::write(&file, "x").unwrap();
        let (base, server) = spawn_mock("200 OK", "not json at all").await;

        let err = upload_to_ipfs_at(&base, &file).await.unwrap_err();
        assert!(err.contains("Failed to parse IPFS response"), "unexpected error: {}", err);
        server.await.unwrap();
        let _ = std::fs::remove_file(file);
    }

    #[tokio::test]
    async fn upload_missing_hash_returns_error() {
        let file = temp_path("upload_nohash");
        std::fs::write(&file, "x").unwrap();
        let (base, server) = spawn_mock("200 OK", "{\"Name\":\"f\"}").await;

        let err = upload_to_ipfs_at(&base, &file).await.unwrap_err();
        assert!(err.contains("Hash field not found"), "unexpected error: {}", err);
        server.await.unwrap();
        let _ = std::fs::remove_file(file);
    }

    #[tokio::test]
    async fn download_success_writes_file() {
        let out = temp_path("download_out");
        let (base, server) = spawn_mock("200 OK", "downloaded content").await;

        download_from_ipfs_at(&base, "QmTest", &out).await.unwrap();
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "downloaded content");
        server.await.unwrap();
        let _ = std::fs::remove_file(out);
    }

    #[tokio::test]
    async fn download_http_error_returns_error() {
        let out = temp_path("download_err");
        let (base, server) = spawn_mock("404 Not Found", "missing").await;

        let err = download_from_ipfs_at(&base, "QmTest", &out).await.unwrap_err();
        assert!(err.contains("IPFS download error (HTTP 404"), "unexpected error: {}", err);
        server.await.unwrap();
    }

    #[tokio::test]
    async fn download_connection_error_returns_error() {
        // 绑定后立即释放端口，确保没人监听 → 连接必失败
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);

        let out = temp_path("download_conn_err");
        let err = download_from_ipfs_at(&base, "QmTest", &out).await.unwrap_err();
        assert!(err.contains("Failed to request IPFS node"), "unexpected error: {}", err);
    }

    #[tokio::test]
    async fn pin_success_returns_ok() {
        let (base, server) = spawn_mock("200 OK", "{\"Pins\":[\"QmTest\"]}").await;
        pin_file_at(&base, "QmTest").await.unwrap();
        server.await.unwrap();
    }

    #[tokio::test]
    async fn pin_http_error_returns_error() {
        let (base, server) = spawn_mock("500 Internal Server Error", "boom").await;
        let err = pin_file_at(&base, "QmTest").await.unwrap_err();
        assert!(err.contains("IPFS pin error (HTTP 500"), "unexpected error: {}", err);
        server.await.unwrap();
    }
}