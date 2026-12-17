use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use manju_core::{
    AiTaskType, CreateProjectInput, ImportCommitRequest, ImportPreviewRequest, ManjuCore,
    PrivacyMode, ProviderType, UpsertModelProfileInput,
};
use serde_json::json;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

async fn spawn_counting_ollama(
    counter: Arc<AtomicUsize>,
    release: Arc<tokio::sync::Semaphore>,
) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let cnt = counter.clone();
            let release = release.clone();
            tokio::spawn(async move {
                let mut buf = vec![0_u8; 65536];
                let _ = socket.read(&mut buf).await.unwrap_or(0);
                cnt.fetch_add(1, Ordering::SeqCst);
                release.acquire().await.unwrap().forget();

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
    let release = Arc::new(tokio::sync::Semaphore::new(2));
    let base_url = spawn_counting_ollama(call_count.clone(), release.clone()).await;

    let temp = TempDir::new().unwrap();
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .expect("init");

    let local = core
        .upsert_model_profile(UpsertModelProfileInput {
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

    let chapters = core.list_chapters(&proj.id, None).await.unwrap();
    let first_chapter = vec![chapters[0].id.clone()];
    let cancelled_before_run = core
        .enqueue_novel_analysis_job(&proj.id, Some(first_chapter.clone()), false)
        .await
        .unwrap();
    core.cancel_job(&proj.id, &cancelled_before_run.id)
        .await
        .unwrap();
    let restarted = core
        .enqueue_novel_analysis_job(&proj.id, Some(first_chapter), false)
        .await
        .unwrap();
    assert_ne!(cancelled_before_run.id, restarted.id);
    assert_eq!(restarted.status, "pending");
    core.cancel_job(&proj.id, &restarted.id).await.unwrap();

    let blocked = core
        .enqueue_novel_analysis_job(&proj.id, None, true)
        .await
        .unwrap();
    let run = core
        .start_analysis_execution(&proj.id, &blocked.id, false, None)
        .await
        .unwrap();
    let core = Arc::new(core);
    let runner = tokio::spawn({
        let core = core.clone();
        async move { core.execute_analysis_job(run).await.unwrap() }
    });
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        while call_count.load(Ordering::SeqCst) < 3 {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let pausing = core.pause_job(&proj.id, &blocked.id).await.unwrap();
    assert_eq!(pausing.status, "running");
    assert!(
        core.start_analysis_execution(&proj.id, &blocked.id, false, None)
            .await
            .is_err()
    );
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert_eq!(call_count.load(Ordering::SeqCst), 3);
    release.add_permits(1);
    assert_eq!(runner.await.unwrap().status, "paused");
    assert_eq!(
        core.list_job_steps(&proj.id, &blocked.id).await.unwrap()[0].status,
        "completed"
    );
    release.add_permits(2);
    assert_eq!(
        core.run_analysis_job(&proj.id, &blocked.id)
            .await
            .unwrap()
            .status,
        "completed"
    );
    assert_eq!(call_count.load(Ordering::SeqCst), 5);

    core.set_privacy_mode(PrivacyMode::Hybrid).await.unwrap();
    let remote = core
        .upsert_model_profile(UpsertModelProfileInput {
            id: None,
            name: "Remote Mock Configuration".to_string(),
            provider_type: ProviderType::Ollama,
            base_url: "https://test-model.invalid".to_string(),
            api_path: None,
            model_name: "remote-a".to_string(),
            api_key: None,
            clear_api_key: false,
            context_length: 16384,
            max_output_tokens: 1024,
            temperature: 0.1,
            timeout_secs: 15,
            max_concurrency: 2,
            is_default: false,
            enabled: true,
        })
        .await
        .unwrap();
    core.set_task_route(AiTaskType::ChapterSummary, Some(remote.id))
        .await
        .unwrap();
    let plan = core
        .preview_analysis_dispatch(&proj.id, None, None)
        .await
        .unwrap();
    assert!(plan.requires_confirmation);
    assert_eq!(plan.destination, "https://test-model.invalid");
    assert_eq!(plan.chapters.len(), 3);
    assert!(
        core.enqueue_novel_analysis_job(&proj.id, None, true)
            .await
            .is_err()
    );
    let remote_job = core
        .enqueue_confirmed_analysis_job(&proj.id, None, true, Some(&plan.confirmation_key))
        .await
        .unwrap();
    assert!(
        core.start_analysis_execution(&proj.id, &remote_job.id, false, None)
            .await
            .is_err()
    );
    core.set_task_route(AiTaskType::ChapterSummary, Some(local.id))
        .await
        .unwrap();
    assert!(
        core.start_analysis_execution(
            &proj.id,
            &remote_job.id,
            false,
            Some(&plan.confirmation_key)
        )
        .await
        .is_err()
    );
    assert_eq!(
        core.get_job_summary(&proj.id, &remote_job.id)
            .await
            .unwrap()
            .status,
        "pending"
    );
    assert_eq!(call_count.load(Ordering::SeqCst), 5);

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

#[tokio::test]
async fn test_progress_callbacks_and_chunk_boundary_pause_resume() {
    let call_count = Arc::new(AtomicUsize::new(0));
    let release = Arc::new(tokio::sync::Semaphore::new(0));
    let base_url = spawn_counting_ollama(call_count.clone(), release.clone()).await;

    let temp = TempDir::new().unwrap();
    let core = Arc::new(
        ManjuCore::initialize(temp.path().to_path_buf())
            .await
            .unwrap(),
    );
    core.set_privacy_mode(PrivacyMode::LocalOnly).await.unwrap();

    // Small context_length (4096 -> max_chunk_chars = 2457) so a ~4500-char chapter splits into 2 chunks
    let _profile = core
        .upsert_model_profile(UpsertModelProfileInput {
            id: None,
            name: "Chunk Pause Ollama".to_string(),
            provider_type: ProviderType::Ollama,
            base_url,
            api_path: Some("/api/chat".to_string()),
            model_name: "qwen3.5:4b".to_string(),
            api_key: None,
            clear_api_key: false,
            context_length: 4096,
            max_output_tokens: 1024,
            temperature: 0.1,
            timeout_secs: 30,
            max_concurrency: 1,
            is_default: true,
            enabled: true,
        })
        .await
        .unwrap();

    let proj = core
        .create_project(CreateProjectInput {
            name: "长章分块暂停测试".to_string(),
            description: String::new(),
            source_title: "长章测试".to_string(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .unwrap();

    // Build a single long chapter with multiple paragraphs (~5000 chars > 2457 -> 3 chunks)
    let para =
        "林渊沿着青石台阶缓步登顶，山雾在剑鞘周围翻涌，远处的钟声回荡在云海之间。".repeat(50);
    let long_novel = format!("第一章 漫长试炼\n{para}\n\n{para}\n\n{para}\n");
    let txt_path = temp.path().join("long_chapter.txt");
    std::fs::write(&txt_path, long_novel).unwrap();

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
    let execution = core
        .start_analysis_execution(&proj.id, &job.id, false, None)
        .await
        .unwrap();

    let progress_events = Arc::new(AtomicUsize::new(0));
    let events_clone = progress_events.clone();
    let core_bg = core.clone();
    let handle = tokio::spawn(async move {
        core_bg
            .execute_analysis_job_with_progress(execution, move |_| {
                events_clone.fetch_add(1, Ordering::SeqCst);
            })
            .await
            .unwrap()
    });

    // Wait until chunk 1 reaches Ollama
    for _ in 0..100 {
        if call_count.load(Ordering::SeqCst) >= 1 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(call_count.load(Ordering::SeqCst), 1);

    // Issue pause while chunk 1 is in flight, then let chunk 1 finish
    core.pause_job(&proj.id, &job.id).await.unwrap();
    release.add_permits(1);

    let paused_job = handle.await.unwrap();
    assert_eq!(paused_job.status, "paused");
    assert_eq!(
        call_count.load(Ordering::SeqCst),
        1,
        "chunk 2 must NOT be dispatched after pause is requested during chunk 1"
    );
    assert!(
        progress_events.load(Ordering::SeqCst) >= 3,
        "live progress callback must fire for claim, chunk progress, interrupt, and finalize"
    );

    // Step must be cleanly reverted to pending (NOT unknown_outcome) so resume works cleanly
    let steps = core.list_job_steps(&proj.id, &job.id).await.unwrap();
    assert_eq!(steps[0].status, "pending");

    // Resume and let all chunks complete
    release.add_permits(4);
    let completed = core.run_analysis_job(&proj.id, &job.id).await.unwrap();
    assert_eq!(completed.status, "completed");

    core.shutdown().await;
}

#[tokio::test]
async fn test_cancel_aborts_inflight_hung_request_immediately() {
    let call_count = Arc::new(AtomicUsize::new(0));
    // Never release any permit: simulates a hung/slow Ollama request that never returns
    let release = Arc::new(tokio::sync::Semaphore::new(0));
    let base_url = spawn_counting_ollama(call_count.clone(), release).await;

    let temp = TempDir::new().unwrap();
    let core = Arc::new(
        ManjuCore::initialize(temp.path().to_path_buf())
            .await
            .unwrap(),
    );
    core.set_privacy_mode(PrivacyMode::LocalOnly).await.unwrap();
    core.upsert_model_profile(UpsertModelProfileInput {
        id: None,
        name: "Hung Local Ollama".to_string(),
        provider_type: ProviderType::Ollama,
        base_url,
        api_path: Some("/api/chat".to_string()),
        model_name: "qwen3.5:4b".to_string(),
        api_key: None,
        clear_api_key: false,
        context_length: 8192,
        max_output_tokens: 1024,
        temperature: 0.1,
        timeout_secs: 120,
        max_concurrency: 1,
        is_default: true,
        enabled: true,
    })
    .await
    .unwrap();

    let proj = core
        .create_project(CreateProjectInput {
            name: "立即取消卡死请求测试".to_string(),
            description: String::new(),
            source_title: "卡死测试".to_string(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .unwrap();

    let txt_path = temp.path().join("hung.txt");
    std::fs::write(&txt_path, "第一章 慢请求测试\n林渊静坐于悬崖之巅。\n").unwrap();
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
    let execution = core
        .start_analysis_execution(&proj.id, &job.id, false, None)
        .await
        .unwrap();

    let core_bg = core.clone();
    let handle =
        tokio::spawn(async move { core_bg.execute_analysis_job(execution).await.unwrap() });

    // Wait until the request is actively in-flight and hung on the mock server
    for _ in 0..100 {
        if call_count.load(Ordering::SeqCst) >= 1 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(call_count.load(Ordering::SeqCst), 1);

    // Calling cancel_job must immediately abort the in-flight HTTP request without waiting
    core.cancel_job(&proj.id, &job.id).await.unwrap();
    let cancelled = tokio::time::timeout(std::time::Duration::from_secs(3), handle)
        .await
        .expect("cancel must abort hung in-flight request within 3 seconds")
        .unwrap();
    assert_eq!(cancelled.status, "cancelled");

    // Local aborted step is cleanly reverted to pending so user can retry later
    let steps = core.list_job_steps(&proj.id, &job.id).await.unwrap();
    assert_eq!(steps[0].status, "pending");

    core.shutdown().await;
}
