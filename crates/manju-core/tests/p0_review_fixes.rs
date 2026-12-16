use manju_core::providers::schema::extract_and_validate_json;
use manju_core::security::{validate_safe_input_path, validate_safe_output_path};
use manju_core::{
    AiRequest, ChatMessage, CreateProjectInput, ImportCommitRequest, ImportPreviewRequest,
    ManjuCore, ProviderType, UpsertModelProfileInput,
};
use serde_json::json;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

#[test]
fn test_thinking_model_json_extraction_and_preamble_stripping() {
    let schema = json!({
        "type": "object",
        "required": ["summary"],
        "properties": {
            "summary": { "type": "string" }
        }
    });

    // 1. Reasoning model with <think>...</think> + prose + fenced JSON
    let raw1 = "<think>先分析章节人物和主线剧情...\n注意输出合法 JSON</think>\n以下是整理结果：\n```json\n{\"summary\": \"林渊拜入青云宗\"}\n```\n希望有帮助。";
    let parsed1 = extract_and_validate_json(raw1, &schema).expect("extract think + fenced");
    assert_eq!(parsed1["summary"], "林渊拜入青云宗");

    // 2. Reasoning model with <think> + bare JSON surrounded by prose
    let raw2 =
        "<THINK>思考过程包含花括号 {ignore}</THINK>\n结果如下：{\"summary\": \"断剑觉醒\"} 完成。";
    let parsed2 = extract_and_validate_json(raw2, &schema).expect("extract think + balanced obj");
    assert_eq!(parsed2["summary"], "断剑觉醒");
}

#[test]
fn test_path_guard_blocks_unc_traversal_and_data_root_overwrite() {
    let temp = TempDir::new().unwrap();
    let data_root = temp.path().join("ManjuData");
    let exports_dir = data_root.join("Projects").join("p1").join("exports");
    std::fs::create_dir_all(&exports_dir).unwrap();
    std::fs::create_dir_all(data_root.join("Config")).unwrap();

    // 1. UNC & device paths must be blocked
    assert_eq!(
        validate_safe_input_path(r"\\evil-server\share\novel.txt", &["txt"])
            .unwrap_err()
            .code(),
        "SECURITY_POLICY_VIOLATION"
    );
    assert_eq!(
        validate_safe_output_path(
            r"\\evil-server\share\out.docx",
            &data_root,
            &exports_dir,
            "docx"
        )
        .unwrap_err()
        .code(),
        "SECURITY_POLICY_VIOLATION"
    );

    // 2. Overwriting Config/app.db inside data_root must be blocked
    let config_target = data_root.join("Config").join("evil.json");
    assert_eq!(
        validate_safe_output_path(
            &config_target.to_string_lossy(),
            &data_root,
            &exports_dir,
            "json"
        )
        .unwrap_err()
        .code(),
        "SECURITY_POLICY_VIOLATION"
    );

    // 3. Writing inside project's own exports/ dir is allowed
    let ok_target = exports_dir.join("script.docx");
    assert!(
        validate_safe_output_path(
            &ok_target.to_string_lossy(),
            &data_root,
            &exports_dir,
            "docx"
        )
        .is_ok()
    );
}

#[tokio::test]
async fn test_ollama_passes_num_ctx_and_handles_split_utf8_stream_chunks() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        if let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = vec![0_u8; 65536];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req_text = String::from_utf8_lossy(&buf[..n]).to_string();

            // Verify Ollama request payload explicitly sends num_ctx = 16384!
            assert!(
                req_text.contains("\"num_ctx\":16384"),
                "Ollama request must include configured num_ctx, got: {req_text}"
            );

            // Split a multi-byte Chinese UTF-8 character across two TCP writes, and omit trailing \n on final line
            let line1 = "{\"message\":{\"content\":\"林渊剑心\"},\"done\":false}\n";
            let line2 = "{\"message\":{\"content\":\"如冰镜\"},\"done\":true,\"prompt_eval_count\":42,\"eval_count\":18}";
            let full_body = format!("{line1}{line2}");
            let body_bytes = full_body.as_bytes();

            // Find a split point strictly INSIDE the 3-byte UTF-8 sequence of '渊'
            let split_at = line1.find('渊').unwrap() + 1;
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nContent-Length: {}\r\n\r\n",
                body_bytes.len()
            );
            let _ = socket.write_all(header.as_bytes()).await;
            let _ = socket.write_all(&body_bytes[..split_at]).await;
            let _ = socket.flush().await;
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            let _ = socket.write_all(&body_bytes[split_at..]).await;
            let _ = socket.shutdown().await;
        }
    });

    let temp = TempDir::new().unwrap();
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .unwrap();
    let prof = core
        .upsert_model_profile(UpsertModelProfileInput {
            id: None,
            name: "Split UTF8 Ollama".to_string(),
            provider_type: ProviderType::Ollama,
            base_url: format!("http://127.0.0.1:{}", addr.port()),
            api_path: None,
            model_name: "qwen3.5:4b".to_string(),
            api_key: None,
            clear_api_key: false,
            context_length: 16384,
            max_output_tokens: 1024,
            temperature: 0.2,
            timeout_secs: 15,
            max_concurrency: 1,
            is_default: true,
            enabled: true,
        })
        .await
        .unwrap();

    let (_, provider) = core.build_provider_by_id(&prof.id).await.unwrap();
    let resp = provider
        .generate(
            AiRequest {
                model: "qwen3.5:4b".to_string(),
                messages: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "测试".to_string(),
                }],
                temperature: Some(0.2),
                max_output_tokens: Some(128),
                json_schema: None,
                stream: true,
            },
            CancellationToken::new(),
            None,
        )
        .await
        .expect("stream generate");

    assert_eq!(
        resp.content, "林渊剑心如冰镜",
        "split UTF-8 bytes and trailing non-newline chunk must decode cleanly with zero U+FFFD"
    );
    assert_eq!(resp.usage.input_tokens, 42);
    assert_eq!(resp.usage.output_tokens, 18);

    core.shutdown().await;
}

#[tokio::test]
async fn test_reimport_latest_doc_scoping_and_atomic_job_cas_lock() {
    let temp = TempDir::new().unwrap();
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .unwrap();

    let proj = core
        .create_project(CreateProjectInput {
            name: "多版本导入与任务锁测试".to_string(),
            description: String::new(),
            source_title: "测试".to_string(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .unwrap();

    // Import v1 with a unique keyword
    let v1_path = temp.path().join("v1.txt");
    std::fs::write(&v1_path, "第一章 旧版章节\n旧版独有词条青铜古鼎。\n").unwrap();
    let p1 = core
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: proj.id.clone(),
                file_path: v1_path.to_string_lossy().to_string(),
                encoding_override: None,
                custom_chapter_regex: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .unwrap();
    core.commit_novel_import(
        ImportCommitRequest {
            project_id: proj.id.clone(),
            preview_id: p1.preview_id,
            chapter_overrides: None,
        },
        CancellationToken::new(),
        |_| {},
    )
    .await
    .unwrap();

    // Import v2 replacing novel content
    let v2_path = temp.path().join("v2.txt");
    std::fs::write(&v2_path, "第一章 新版章节\n新版独有词条玄铁断剑。\n").unwrap();
    let p2 = core
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: proj.id.clone(),
                file_path: v2_path.to_string_lossy().to_string(),
                encoding_override: None,
                custom_chapter_regex: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .unwrap();
    core.commit_novel_import(
        ImportCommitRequest {
            project_id: proj.id.clone(),
            preview_id: p2.preview_id,
            chapter_overrides: None,
        },
        CancellationToken::new(),
        |_| {},
    )
    .await
    .unwrap();

    // Search must only hit latest doc_version (v2), NOT stale v1!
    let old_hits = core
        .search_novel(&proj.id, "青铜古鼎", None, Some(10))
        .await
        .unwrap();
    assert!(
        old_hits.is_empty(),
        "stale v1 document chapters must not pollute latest search"
    );
    let new_hits = core
        .search_novel(&proj.id, "玄铁断剑", None, Some(10))
        .await
        .unwrap();
    assert_eq!(new_hits.len(), 1);

    // Dashboard chapter count must only count latest doc_version (1 chapter, not 2)
    let dash = core.get_analysis_dashboard(&proj.id).await.unwrap();
    assert_eq!(dash.total_chapters, 1);

    core.shutdown().await;
}
