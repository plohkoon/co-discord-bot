//! Throughput and memory of the job queue: enqueue N no-op jobs, then run a
//! worker until all are done. `cargo run --release -p co-jobs --example bench -- 2000`

use std::time::{Duration, Instant};

use co_core::database::{Database, DatabaseConfig};
use co_jobs::{Job, JobContext, JobError, Queue, Registry, Worker, WorkerConfig};
use diesel::prelude::*;
use diesel::sql_types::BigInt;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

#[derive(Serialize, Deserialize)]
struct Noop {
    n: u32,
}

impl Job for Noop {
    const KIND: &'static str = "bench.noop";

    async fn perform(self, _: JobContext) -> Result<(), JobError> {
        Ok(())
    }
}

#[derive(QueryableByName)]
struct Count {
    #[diesel(sql_type = BigInt)]
    n: i64,
}

fn rss(field: &str) -> String {
    std::fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find(|l| l.starts_with(field))
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .to_owned()
}

#[tokio::main]
async fn main() {
    let n: u32 = std::env::args().nth(1).map_or(2000, |a| a.parse().unwrap());
    let dir = tempfile::tempdir().unwrap();
    let url = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
    let jobs_db = Database::connect(&DatabaseConfig {
        url: url("jobs.sqlite3"),
        pool_size: 5,
    })
    .unwrap();
    co_jobs::migrate(&jobs_db).unwrap();
    let db = Database::connect(&DatabaseConfig {
        url: url("app.sqlite3"),
        pool_size: 2,
    })
    .unwrap();
    let queue = Queue::new(jobs_db.clone());
    let ctx = JobContext {
        db,
        queue: queue.clone(),
        discord: None,
        integrations: co_integrations::Integrations::new(Default::default()),
    };
    println!("baseline rss_kb={}", rss("VmRSS:"));

    let started = Instant::now();
    for i in 0..n {
        queue.enqueue(Noop { n: i }).await.unwrap();
    }
    let enqueue = started.elapsed();

    let shutdown = CancellationToken::new();
    let worker = tokio::spawn(
        Worker::new(
            Registry::new().register::<Noop>(),
            ctx,
            WorkerConfig::default(),
        )
        .run(shutdown.clone()),
    );
    let started = Instant::now();
    loop {
        let done = jobs_db
            .run(|conn| {
                diesel::sql_query("SELECT count(*) AS n FROM jobs WHERE status = 'succeeded'")
                    .get_result::<Count>(conn)
            })
            .await
            .unwrap()
            .n;
        if done == i64::from(n) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let drain = started.elapsed();
    shutdown.cancel();
    worker.await.unwrap().unwrap();

    println!(
        "jobs={n} enqueue_ms={} enqueue_per_s={:.0} drain_ms={} run_per_s={:.0} peak_rss_kb={}",
        enqueue.as_millis(),
        f64::from(n) / enqueue.as_secs_f64(),
        drain.as_millis(),
        f64::from(n) / drain.as_secs_f64(),
        rss("VmHWM:"),
    );
}
