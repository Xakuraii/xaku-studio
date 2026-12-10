CREATE INDEX idx_tasks_run ON tasks(pipeline_run_id, created_at);
CREATE INDEX idx_tasks_auto_dub_project ON tasks(project_id, created_at)
WHERE task_type = 'pipeline.mix_and_subtitles' AND pipeline_run_id IS NOT NULL;
