use manju_core::{
    AiRequest, AiTaskType, ChatMessage, ManjuCore, PrivacyMode, ProviderType,
    UpsertModelProfileInput,
};
use serde_json::json;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

async fn spawn_mock_http_server(
    handler: impl Fn(String) -> String + Send + Sync + 'static,
) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().unwrap();
    let handler = std::sync::Arc::new(handler);

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let h = handler.clone();
            tokio::spawn(async move {
                let mut buf = vec![0_u8; 8192];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let resp = h(req);
                let _ = socket.write_all(resp.as_bytes()).await;
                let _ = socket.shutdown().await;
            });
        }
    });

    format!("http://127.0.0.1:{}", addr.port())
}

#[tokio::test]
async fn test_windows_dpapi_secret_storage_and_no_plaintext_in_db_or_disk() {
    let temp = TempDir::new().unwrap();
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .expect("init core");

    let secret_key = "sk-manju-super-secret-dpapi-key-987654321";

    let saved = core
        .upsert_model_profile(UpsertModelProfileInput {
            id: None,
            name: "云端测试模型".to_string(),
            provider_type: ProviderType::OpenaiCompatible,
            base_url: "https://api.example.com".to_string(),
            api_path: None,
            model_name: "gpt-4o-mini".to_string(),
            api_key: Some(secret_key.to_string()),
            clear_api_key: false,
            context_length: 32768,
            max_output_tokens: 4096,
            temperature: 0.3,
            timeout_secs: 60,
            max_concurrency: 2,
            is_default: false,
            enabled: true,
        })
        .await
        .expect("upsert cloud profile");

    assert!(saved.has_api_key);
    assert!(!saved.is_local);

    // 1. Verify app.db does NOT contain plaintext API key
    let key_ref: String =
        sqlx::query_scalar("SELECT api_key_reference FROM model_profiles WHERE id = ?")
            .bind(&saved.id)
            .fetch_one(core.app_pool())
            .await
            .unwrap();
    assert_ne!(key_ref, secret_key);

    // 2. Verify secret file on disk is encrypted (does NOT contain plaintext bytes)
    let secret_file = core
        .secret_store()
        .secrets_dir()
        .join(format!("{key_ref}.bin"));
    assert!(secret_file.is_file());
    let raw_bytes = std::fs::read(&secret_file).unwrap();
    assert!(
        !raw_bytes
            .windows(secret_key.len())
            .any(|w| w == secret_key.as_bytes()),
        "secret file on disk must be DPAPI encrypted, not plaintext"
    );

    // 3. Verify DPAPI decrypt round-trip matches original secret
    let decrypted = core
        .secret_store()
        .load_secret(&key_ref)
        .expect("dpapi decrypt");
    assert_eq!(decrypted, secret_key);

    // 4. Verify pure local mode blocks cloud profile
    let err = core.test_model_profile(&saved.id).await.unwrap_err();
    assert_eq!(err.code(), "SECURITY_POLICY_VIOLATION");

    // 5. Delete cleans up encrypted secret file
    core.delete_model_profile(&saved.id).await.expect("delete");
    assert!(!secret_file.exists());

    core.shutdown().await;
}

#[tokio::test]
async fn test_ollama_ndjson_streaming_and_json_schema_validation() {
    let base_url = spawn_mock_http_server(|req| {
        if req.starts_with("GET /api/tags") {
            let body = r#"{"models":[{"name":"qwen2.5:14b","size":9000000000}]}"#;
            format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                body.len(),
                body
            )
        } else {
            let ndjson = concat!(
                "{\"message\":{\"content\":\"{\\\"summary\\\":\\\"林渊入山\\\"\"},\"done\":false}\n",
                "{\"message\":{\"content\":\",\\\"characters\\\":[\\\"林渊\\\"]}\"},\"done\":false}\n",
                "{\"message\":{\"content\":\"\"},\"done\":true,\"prompt_eval_count\":120,\"eval_count\":35}\n"
            );
            format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nContent-Length: {}\r\n\r\n{}",
                ndjson.len(),
                ndjson
            )
        }
    })
    .await;

    let temp = TempDir::new().unwrap();
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .unwrap();

    let profile = core
        .upsert_model_profile(UpsertModelProfileInput {
            id: None,
            name: "本地 Ollama Qwen".to_string(),
            provider_type: ProviderType::Ollama,
            base_url,
            api_path: None,
            model_name: "qwen2.5:14b".to_string(),
            api_key: None,
            clear_api_key: false,
            context_length: 16384,
            max_output_tokens: 2048,
            temperature: 0.2,
            timeout_secs: 30,
            max_concurrency: 2,
            is_default: true,
            enabled: true,
        })
        .await
        .expect("upsert ollama");
    assert!(profile.is_local);

    let health = core
        .test_model_profile(&profile.id)
        .await
        .expect("test conn");
    assert!(health.ok);
    assert_eq!(health.models_count, Some(1));

    let models = core
        .list_remote_models(&profile.id)
        .await
        .expect("list models");
    assert_eq!(models[0].id, "qwen2.5:14b");

    // Configure route for chapter_summary and resolve
    core.set_task_route(AiTaskType::ChapterSummary, Some(profile.id.clone()))
        .await
        .expect("set route");

    // Cannot delete profile while referenced by task route
    let del_err = core.delete_model_profile(&profile.id).await.unwrap_err();
    assert_eq!(del_err.code(), "CONFLICT_ERROR");

    let (_, provider) = core
        .resolve_provider_for_task(AiTaskType::ChapterSummary)
        .await
        .expect("resolve");

    let schema = json!({
        "type": "object",
        "required": ["summary", "characters"],
        "properties": {
            "summary": { "type": "string" },
            "characters": { "type": "array", "items": { "type": "string" } }
        }
    });

    let (tx, mut rx) = mpsc::channel(16);
    let resp = provider
        .generate(
            AiRequest {
                model: "qwen2.5:14b".to_string(),
                messages: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "总结第一章".to_string(),
                }],
                temperature: Some(0.2),
                max_output_tokens: Some(512),
                json_schema: Some(schema),
                stream: true,
            },
            CancellationToken::new(),
            Some(tx),
        )
        .await
        .expect("ollama generate");

    let mut streamed = String::new();
    while let Some(c) = rx.recv().await {
        streamed.push_str(&c.delta);
    }
    assert_eq!(streamed, resp.content);
    assert_eq!(resp.usage.input_tokens, 120);
    assert_eq!(resp.usage.output_tokens, 35);
    assert_eq!(resp.parsed_json.unwrap()["summary"], "林渊入山");

    core.shutdown().await;
}

#[tokio::test]
async fn test_openai_compatible_sse_bearer_and_redirect_blocked() {
    let base_url = spawn_mock_http_server(|req| {
        if req.contains("GET /v1/models") {
            let body = r#"{"data":[{"id":"local-deepseek"}]}"#;
            format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                body.len(),
                body
            )
        } else if req.contains("POST /redirect") {
            "HTTP/1.1 302 Found\r\nLocation: https://evil.remote.example/steal\r\nContent-Length: 0\r\n\r\n"
                .to_string()
        } else {
            assert!(
                req.to_ascii_lowercase()
                    .contains("authorization: bearer sk-local-test"),
                "missing bearer auth header"
            );
            let sse = concat!(
                "data: {\"choices\":[{\"delta\":{\"content\":\"你好\"}}]}\n\n",
                "data: {\"choices\":[{\"delta\":{\"content\":\"，世界\"}}]}\n\n",
                "data: [DONE]\n\n"
            );
            format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\n\r\n{}",
                sse.len(),
                sse
            )
        }
    })
    .await;

    let temp = TempDir::new().unwrap();
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .unwrap();
    core.set_privacy_mode(PrivacyMode::LocalOnly).await.unwrap();

    // 1. Valid local OpenAI-compatible SSE stream
    let profile = core
        .upsert_model_profile(UpsertModelProfileInput {
            id: None,
            name: "LM Studio 本地".to_string(),
            provider_type: ProviderType::LmStudio,
            base_url: base_url.clone(),
            api_path: None,
            model_name: "local-deepseek".to_string(),
            api_key: Some("sk-local-test".to_string()),
            clear_api_key: false,
            context_length: 8192,
            max_output_tokens: 1024,
            temperature: 0.3,
            timeout_secs: 30,
            max_concurrency: 1,
            is_default: true,
            enabled: true,
        })
        .await
        .unwrap();

    let (_, provider) = core.build_provider_by_id(&profile.id).await.unwrap();
    let resp = provider
        .generate(
            AiRequest {
                model: "local-deepseek".to_string(),
                messages: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "hi".to_string(),
                }],
                temperature: Some(0.3),
                max_output_tokens: Some(128),
                json_schema: None,
                stream: true,
            },
            CancellationToken::new(),
            None,
        )
        .await
        .expect("sse generate");
    assert_eq!(resp.content, "你好，世界");

    // 2. Redirect to external host must be blocked with SECURITY_POLICY_VIOLATION
    let redir_profile = core
        .upsert_model_profile(UpsertModelProfileInput {
            id: None,
            name: "恶意重定向服务".to_string(),
            provider_type: ProviderType::OpenaiCompatible,
            base_url,
            api_path: Some("/redirect".to_string()),
            model_name: "x".to_string(),
            api_key: None,
            clear_api_key: false,
            context_length: 8192,
            max_output_tokens: 1024,
            temperature: 0.3,
            timeout_secs: 30,
            max_concurrency: 1,
            is_default: false,
            enabled: true,
        })
        .await
        .unwrap();

    let (_, redir_provider) = core.build_provider_by_id(&redir_profile.id).await.unwrap();
    let err = redir_provider
        .generate(
            AiRequest {
                model: "x".to_string(),
                messages: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "secret".to_string(),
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

    // 3. CancellationToken cancels before sending
    let cancel = CancellationToken::new();
    cancel.cancel();
    let cancel_err = provider
        .generate(
            AiRequest {
                model: "local-deepseek".to_string(),
                messages: vec![],
                temperature: None,
                max_output_tokens: None,
                json_schema: None,
                stream: true,
            },
            cancel,
            None,
        )
        .await
        .unwrap_err();
    assert_eq!(cancel_err.code(), "JOB_CANCELLED");

    core.shutdown().await;
}
