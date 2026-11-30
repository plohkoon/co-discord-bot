//! Runs the long-lived subsystems (web now; Discord gateway and job workers
//! later) and ties their lifetimes together, as the Rails Puma plugin does.
//!
//! A subsystem that stops before shutdown was requested has failed, even if it
//! returned `Ok`, so everything comes down and the process exits non-zero for
//! Fly to restart it. Running half the app (web without the gateway, say)
//! would be worse than a restart.

use std::future::Future;
use std::time::Duration;

use anyhow::{Result, anyhow};
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

/// How long subsystems get to finish in-flight work after a shutdown signal.
const GRACE: Duration = Duration::from_secs(10);

pub struct Supervisor {
    shutdown: CancellationToken,
    tasks: JoinSet<(&'static str, Result<()>)>,
}

impl Supervisor {
    pub fn new() -> Self {
        Self {
            shutdown: CancellationToken::new(),
            tasks: JoinSet::new(),
        }
    }

    /// Cancelled when the process is shutting down. Pass a child of it to each
    /// subsystem.
    pub fn shutdown_token(&self) -> CancellationToken {
        self.shutdown.child_token()
    }

    pub fn spawn<F, E>(&mut self, name: &'static str, subsystem: F)
    where
        F: Future<Output = Result<(), E>> + Send + 'static,
        E: Into<anyhow::Error>,
    {
        self.tasks
            .spawn(async move { (name, subsystem.await.map_err(Into::into)) });
    }

    /// Wait for a shutdown signal or a subsystem failure, then stop the rest.
    pub async fn run(mut self) -> Result<()> {
        let outcome = tokio::select! {
            () = shutdown_signal() => {
                tracing::info!("shutdown requested");
                Ok(())
            }
            Some(joined) = self.tasks.join_next() => {
                let failure = match joined {
                    Ok((name, Ok(()))) => anyhow!("{name} stopped unexpectedly"),
                    Ok((name, Err(error))) => error.context(format!("{name} failed")),
                    Err(join_error) => anyhow!("a subsystem panicked: {join_error}"),
                };
                tracing::error!(error = format!("{failure:#}"), "subsystem stopped; shutting down");
                Err(failure)
            }
        };

        self.shutdown.cancel();
        let drained = tokio::time::timeout(GRACE, async {
            while let Some(joined) = self.tasks.join_next().await {
                if let Ok((name, Err(error))) = joined {
                    tracing::warn!(
                        subsystem = name,
                        error = format!("{error:#}"),
                        "error during shutdown"
                    );
                }
            }
        })
        .await;
        if drained.is_err() {
            tracing::warn!(grace = ?GRACE, "subsystems did not stop in time; aborting them");
            self.tasks.shutdown().await;
        }
        outcome
    }
}

async fn shutdown_signal() {
    let ctrl_c = tokio::signal::ctrl_c();
    #[cfg(unix)]
    {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("install SIGTERM handler");
        tokio::select! {
            _ = ctrl_c => {}
            _ = term.recv() => {}
        }
    }
    #[cfg(not(unix))]
    let _ = ctrl_c.await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_subsystem_exiting_early_brings_down_the_rest() {
        let mut supervisor = Supervisor::new();
        let other = supervisor.shutdown_token();
        supervisor.spawn("steady", async move {
            other.cancelled().await;
            Ok::<_, anyhow::Error>(())
        });
        supervisor.spawn("flaky", async { Err::<(), _>(anyhow!("boom")) });

        let error = supervisor.run().await.unwrap_err();
        assert_eq!(format!("{error:#}"), "flaky failed: boom");
    }

    #[tokio::test]
    async fn returning_ok_early_is_still_a_failure() {
        let mut supervisor = Supervisor::new();
        supervisor.spawn("quitter", async { Ok::<_, anyhow::Error>(()) });
        let error = supervisor.run().await.unwrap_err();
        assert_eq!(error.to_string(), "quitter stopped unexpectedly");
    }
}
