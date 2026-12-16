ALTER TABLE jobs ADD COLUMN control_request TEXT
    CHECK (control_request IN ('pause', 'cancel'));

-- Older releases could mark a job paused or cancelled before its worker stopped.
UPDATE job_steps SET status = 'unknown_outcome', last_error = '升级前的请求结果未知，待人工确认'
WHERE status IN ('running', 'cancelled') AND job_id IN (
    SELECT id FROM jobs WHERE task_type = 'novel_analysis' AND status IN ('paused', 'cancelled')
);

UPDATE jobs SET status = 'unknown_outcome', lease_until = NULL,
    current_step = '存在结果未知的 AI 请求，待人工确认重试或跳过'
WHERE status IN ('paused', 'cancelled') AND EXISTS (
    SELECT 1 FROM job_steps WHERE job_id = jobs.id AND status = 'unknown_outcome'
);
