-- The job queue. Lives in its own SQLite file (storage/rust_jobs.sqlite3), so
-- job bookkeeping never waits on the application database's single writer.
-- Owned by the Rust app; the Rails-owned schema is untouched.
CREATE TABLE jobs (
  id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
  -- Which handler runs it, e.g. "jobs.prune_finished".
  kind TEXT NOT NULL,
  -- The job's arguments, as JSON.
  args TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'pending'
    CHECK (status IN ('pending', 'running', 'succeeded', 'failed', 'cancelled')),
  -- Not before this time. Retries move it forward.
  run_at TIMESTAMP NOT NULL,
  attempts INTEGER NOT NULL DEFAULT 0,
  max_attempts INTEGER NOT NULL,
  -- Optional idempotency key: a second enqueue with the same key is a no-op
  -- for as long as the first row exists (finished rows are pruned after a
  -- retention period). NULLs never collide.
  unique_key TEXT,
  -- The most recent failure, kept after a later attempt succeeds.
  last_error TEXT,
  created_at TIMESTAMP NOT NULL,
  started_at TIMESTAMP,
  finished_at TIMESTAMP
);

-- The worker's only hot query: the next due pending job.
CREATE INDEX index_jobs_on_run_at_when_pending ON jobs (run_at, id) WHERE status = 'pending';
CREATE UNIQUE INDEX index_jobs_on_unique_key ON jobs (unique_key);
-- Pruning and dashboards.
CREATE INDEX index_jobs_on_status_and_finished_at ON jobs (status, finished_at);
