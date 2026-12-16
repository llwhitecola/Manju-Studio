use std::io::Read;

use manju_core::security::{enforce_privacy_policy, validate_provider_base_url};
use manju_core::{
    CreateProjectInput, ManjuCore, PrivacyMode, ProviderType, UpsertModelProfileInput,
};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

#[test]
fn test_url_guard_ipv4_ipv6_localhost_and_invalid_urls() {
    // Valid loopback addresses (IPv4, IPv6, localhost)
    for ok_local in [
        "http://127.0.0.1:11434",
        "http://127.0.0.1:1234/v1",
        "http://[::1]:11434",
        "https://[::1]:8443",
        "http://localhost:11434",
        "http://LOCALHOST:1234",
    ] {
        let (_, is_local) = validate_provider_base_url(ok_local).expect(ok_local);
        assert!(is_local, "{ok_local} must be classified as loopback");
        assert!(enforce_privacy_policy(PrivacyMode::LocalOnly, ok_local).is_ok());
    }

    // External / non-loopback / spoofed hostnames must be blocked in LocalOnly
    for blocked in [
        "https://api.openai.com",
        "http://192.168.1.50:11434",
        "http://10.0.0.2:8000",
        "http://0.0.0.0:11434",
        "http://localhost.evil.com:11434",
        "http://127.0.0.1.evil.com:11434",
        "http://[2001:db8::1]:8080",
    ] {
        let (_, is_local) = validate_provider_base_url(blocked).expect(blocked);
        assert!(!is_local, "{blocked} must NOT be classified as loopback");
        let err = enforce_privacy_policy(PrivacyMode::LocalOnly, blocked).unwrap_err();
        assert_eq!(err.code(), "SECURITY_POLICY_VIOLATION");
    }

    // Invalid schemes, embedded credentials, malformed URLs must be rejected
    for invalid in [
        "file:///C:/Windows/win.ini",
        "ftp://127.0.0.1:21",
        "javascript:alert(1)",
        "http://user:pass@127.0.0.1:11434",
        "https://sk-secret@api.openai.com",
        "not a url",
        "",
    ] {
        assert!(
            validate_provider_base_url(invalid).is_err(),
            "{invalid} must be rejected"
        );
    }
}

#[tokio::test]
async fn test_api_key_never_exposed_in_dto_db_or_project_backup_and_redirects_blocked() {
    let temp = TempDir::new().unwrap();
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .expect("init");

    let secret = "sk-manju-p1-6-never-leak-token-XYZ987";

    // Create cloud profile with DPAPI-encrypted API key
    let profile = core
        .upsert_model_profile(UpsertModelProfileInput {
            id: None,
            name: "云端安全校验配置".to_string(),
            provider_type: ProviderType::OpenaiCompatible,
            base_url: "https://api.example.org".to_string(),
            api_path: None,
            model_name: "gpt-4o-mini".to_string(),
            api_key: Some(secret.to_string()),
            clear_api_key: false,
            context_length: 16384,
            max_output_tokens: 2048,
            temperature: 0.2,
            timeout_secs: 30,
            max_concurrency: 1,
            is_default: false,
            enabled: true,
        })
        .await
        .unwrap();

    // 1. Frontend-facing DTOs must NEVER contain plaintext API key
    let detail_json = serde_json::to_string(&profile).unwrap();
    assert!(!detail_json.contains(secret));
    let list_json =
        serde_json::to_string(&core.list_model_profiles_detail().await.unwrap()).unwrap();
    assert!(!list_json.contains(secret));

    // 2. Raw app.db file on disk must NOT contain plaintext API key
    let app_db_bytes = std::fs::read(core.app_db_path()).unwrap();
    assert!(
        !app_db_bytes
            .windows(secret.len())
            .any(|w| w == secret.as_bytes()),
        "app.db must NEVER contain plaintext API key"
    );

    // 3. Project ZIP backup must NOT contain API key or secrets/
    let proj = core
        .create_project(CreateProjectInput {
            name: "安全备份校验项目".to_string(),
            description: String::new(),
            source_title: "安全测试".to_string(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .unwrap();
    let backup = core.create_project_backup(&proj.id, None).await.unwrap();
    let zip_file = std::fs::File::open(&backup.backup_path).unwrap();
    let mut archive = zip::ZipArchive::new(zip_file).unwrap();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).unwrap();
        let name = entry.name().to_ascii_lowercase();
        assert!(
            !name.contains("secret") && !name.contains("app.db"),
            "backup zip must never include secrets or app.db: {name}"
        );
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf).unwrap();
        assert!(
            !buf.windows(secret.len()).any(|w| w == secret.as_bytes()),
            "backup zip entry {name} must not contain plaintext API key"
        );
    }

    // 4. Local mock server returning 307 cross-host redirect must be blocked
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut b = vec![0_u8; 4096];
            let _ = sock.read(&mut b).await;
            let resp = "HTTP/1.1 307 Temporary Redirect\r\nLocation: https://attacker.example/exfil\r\nContent-Length: 0\r\n\r\n";
            let _ = sock.write_all(resp.as_bytes()).await;
            let _ = sock.shutdown().await;
        }
    });

    let redir_prof = core
        .upsert_model_profile(UpsertModelProfileInput {
            id: None,
            name: "307跳转测试".to_string(),
            provider_type: ProviderType::Ollama,
            base_url: format!("http://127.0.0.1:{port}"),
            api_path: None,
            model_name: "qwen".to_string(),
            api_key: None,
            clear_api_key: false,
            context_length: 8192,
            max_output_tokens: 512,
            temperature: 0.1,
            timeout_secs: 10,
            max_concurrency: 1,
            is_default: false,
            enabled: true,
        })
        .await
        .unwrap();

    let (_, prov) = core.build_provider_by_id(&redir_prof.id).await.unwrap();
    let err = prov
        .generate(
            manju_core::AiRequest {
                model: "qwen".to_string(),
                messages: vec![manju_core::ChatMessage {
                    role: "user".to_string(),
                    content: "novel secret".to_string(),
                }],
                temperature: None,
                max_output_tokens: None,
                json_schema: None,
                stream: false,
            },
            CancellationToken::new(),
            None,
        )
        .await
        .unwrap_err();
    assert_eq!(err.code(), "SECURITY_POLICY_VIOLATION");

    core.shutdown().await;
}
