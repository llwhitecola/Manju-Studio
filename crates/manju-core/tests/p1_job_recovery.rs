use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use manju_core::{
    CreateProjectInput, ImportCommitRequest, ImportPreviewRequest, ManjuCore, ProviderType,
    UpsertModelProfileInput,
};
use serde_json::json;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

async fn spawn_counting_ollama(counter: Arc<AtomicUsize>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let cnt = counter.clone();
            tokio::spawn(async move {
                let mut buf = vec![0_u8; 65536];
                let _ = socket.read(&mut buf).await.unwrap_or(0);
                cnt.fetch_add(1, Ordering::SeqCst);

                let body = json!({
                    "message": {
                        "content": json!({
                            "summary": "章节分析正常完成。",
                            "characters": [],
                            "relationships": [],
                            "world_rules": [],
                            "events": [],
                            "foreshadowing": []
                        }).to_string()
                    },
                    "done": true,
                    "prompt_eval_count": 50,
                    "eval_count": 40
                })
                .to_string();

                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = socket.write_all(resp.as_bytes()).await;
                let _ = socket.shutdown().await;
            });
        }
    });

    format!("http://127.0.0.1:{}", addr.port())
}

#[tokio::test]
async fn test_unknown_outcome_recovery_prevents_silent_duplicate_billing_and_supports_skip_or_retry()
 {
    let call_count = Arc::new(AtomicUsize::new(0));
    let base_url = spawn_counting_ollama(call_count.clone()).await;

    let temp = TempDir::new().unwrap();
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .expect("init");

    core.upsert_model_profile(UpsertModelProfileInput {
        id: None,
        name: "Mock Recovery Ollama".to_string(),
        provider_type: ProviderType::Ollama,
        base_url,
        api_path: None,
        model_name: "qwen2.5:14b".to_string(),
        api_key: None,
        clear_api_key: false,
        context_length: 16384,
        max_output_tokens: 1024,
        temperature: 0.1,
        timeout_secs: 15,
        max_concurrency: 2,
        is_default: true,
        enabled: true,
    })
    .await
    .unwrap();

    let proj = core
        .create_project(CreateProjectInput {
            name: "任务异常恢复测试".to_string(),
            description: "P1-5 unknown_outcome 验证".to_string(),
            source_title: "恢复测试".to_string(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .unwrap();

    let txt_path = temp.path().join("recovery.txt");
    std::fs::write(
        &txt_path,
        "第一章 起点\n林渊出发。\n\n第二章 中途\n林渊遇险。\n\n第三章 终点\n林渊破局。\n",
    )
    .unwrap();

    let prev = core
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: proj.id.clone(),
                file_path: txt_path.to_string_lossy().to_string(),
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
            preview_id: prev.preview_id,
            chapter_overrides: None,
        },
        CancellationToken::new(),
        |_| {},
    )
    .await
    .unwrap();

    // Verify PRAGMA foreign_key_check is 100% clean after 0003_job_unknown_outcome migration
    let pool = core.get_project_pool_for_id(&proj.id).await.unwrap();
    let fk_errors: Vec<(String,)> =
        sqlx::query_as("SELECT \"table\" FROM pragma_foreign_key_check")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert!(
        fk_errors.is_empty(),
        "PRAGMA foreign_key_check must have 0 violations after migration 0003"
    );

    // 1. Enqueue 3-chapter job and simulate crash mid-request on Step 1 (job=running, step1=running, lease expired)
    let job = core
        .enqueue_novel_analysis_job(&proj.id, None, false)
        .await
        .unwrap();
    let steps = core.list_job_steps(&proj.id, &job.id).await.unwrap();
    assert_eq!(steps.len(), 3);

    sqlx::query(
        "UPDATE jobs SET status = 'running', lease_until = '2020-01-01T00:00:00.000Z' WHERE id = ?",
    )
    .bind(&job.id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("UPDATE job_steps SET status = 'running', attempt = 1 WHERE id = ?")
        .bind(&steps[0].id)
        .execute(&pool)
        .await
        .unwrap();

    // 2. Recover stale jobs -> MUST mark as unknown_outcome (NOT pending!)
    let recovered = core.recover_stale_jobs(&proj.id).await.unwrap();
    assert_eq!(recovered, 1);

    let job_after = core.get_job_summary(&proj.id, &job.id).await.unwrap();
    assert_eq!(job_after.status, "unknown_outcome");

    let steps_after = core.list_job_steps(&proj.id, &job.id).await.unwrap();
    assert_eq!(steps_after[0].status, "unknown_outcome");
    assert!(
        steps_after[0]
            .last_error
            .as_deref()
            .unwrap_or("")
            .contains("重复计费")
    );

    // 3. Calling run_analysis_job BEFORE user confirmation MUST NOT silently resend Step 1!
    let blocked_run = core.run_analysis_job(&proj.id, &job.id).await.unwrap();
    assert_eq!(blocked_run.status, "unknown_outcome");
    assert_eq!(
        call_count.load(Ordering::SeqCst),
        0,
        "unknown_outcome step must NEVER be silently resent without user decision"
    );

    // 4. User explicitly chooses 'skip' on Step 1 -> job becomes pending, runs Steps 2 & 3 only!
    let after_skip = core
        .resolve_unknown_outcome_step(&proj.id, &job.id, &steps[0].id, "skip")
        .await
        .unwrap();
    assert_eq!(after_skip.status, "pending");

    let completed = core.run_analysis_job(&proj.id, &job.id).await.unwrap();
    assert_eq!(completed.status, "completed");
    assert_eq!(
        call_count.load(Ordering::SeqCst),
        2,
        "only steps 2 and 3 should have been sent to AI provider after skipping step 1"
    );

    // 5. Simulate another crash on a rerun job and verify user 'retry' path + pause/cancel
    let job2 = core
        .enqueue_novel_analysis_job(&proj.id, None, true)
        .await
        .unwrap();
    let steps2 = core.list_job_steps(&proj.id, &job2.id).await.unwrap();
    sqlx::query(
        "UPDATE jobs SET status = 'running', lease_until = '2020-01-01T00:00:00.000Z' WHERE id = ?",
    )
    .bind(&job2.id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("UPDATE job_steps SET status = 'running', attempt = 1 WHERE id = ?")
        .bind(&steps2[0].id)
        .execute(&pool)
        .await
        .unwrap();

    core.recover_stale_jobs(&proj.id).await.unwrap();
    let after_retry = core
        .resolve_unknown_outcome_step(&proj.id, &job2.id, &steps2[0].id, "retry")
        .await
        .unwrap();
    assert_eq!(after_retry.status, "pending");

    // Pause & Cancel verification
    let paused = core.pause_job(&proj.id, &job2.id).await.unwrap();
    assert_eq!(paused.status, "paused");
    let cancelled = core.cancel_job(&proj.id, &job2.id).await.unwrap();
    assert_eq!(cancelled.status, "cancelled");

    core.shutdown().await;
}

#[tokio::test]
async fn test_provider_down_records_failure_reason_and_recovers_on_retry() {
    let temp = TempDir::new().unwrap();
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .expect("init");

    // Point to an unused local port (simulates model service suddenly exiting / unreachable)
    let dead_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let dead_port = dead_listener.local_addr().unwrap().port();
    drop(dead_listener);

    core.upsert_model_profile(UpsertModelProfileInput {
        id: None,
        name: "Dead Local Ollama".to_string(),
        provider_type: ProviderType::Ollama,
        base_url: format!("http://127.0.0.1:{dead_port}"),
        api_path: None,
        model_name: "qwen2.5:14b".to_string(),
        api_key: None,
        clear_api_key: false,
        context_length: 16384,
        max_output_tokens: 1024,
        temperature: 0.1,
        timeout_secs: 5,
        max_concurrency: 1,
        is_default: true,
        enabled: true,
    })
    .await
    .unwrap();

    let proj = core
        .create_project(CreateProjectInput {
            name: "服务断连测试".to_string(),
            description: String::new(),
            source_title: "断连测试".to_string(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .unwrap();

    let txt_path = temp.path().join("down.txt");
    std::fs::write(&txt_path, "第一章 断连测试\n林渊站立山门。\n").unwrap();
    let prev = core
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: proj.id.clone(),
                file_path: txt_path.to_string_lossy().to_string(),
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
            preview_id: prev.preview_id,
            chapter_overrides: None,
        },
        CancellationToken::new(),
        |_| {},
    )
    .await
    .unwrap();

    let job = core
        .enqueue_novel_analysis_job(&proj.id, None, false)
        .await
        .unwrap();
    let failed_job = core.run_analysis_job(&proj.id, &job.id).await.unwrap();
    assert_eq!(failed_job.status, "failed");

    let steps = core.list_job_steps(&proj.id, &job.id).await.unwrap();
    assert_eq!(steps[0].status, "failed");
    assert_eq!(steps[0].attempt, 1);
    assert!(
        steps[0].last_error.is_some(),
        "failed step must record error reason"
    );

    // Reset failed steps for retry
    let reset = core
        .reset_failed_steps_for_retry(&proj.id, &job.id)
        .await
        .unwrap();
    assert_eq!(reset.status, "pending");

    core.shutdown().await;
}
