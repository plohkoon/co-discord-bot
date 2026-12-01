use std::sync::{Arc, OnceLock};

use co_core::database::Database;
use co_jobs::Queue;
use twilight_http::Client;
use twilight_model::id::Id;
use twilight_model::id::marker::ApplicationMarker;

/// What event handlers can reach. Cheap to clone: everything inside is a
/// handle, so each event's task gets its own copy.
#[derive(Clone)]
pub struct Bot {
    pub http: Arc<Client>,
    pub db: Database,
    pub jobs: Queue,
    /// Learned from READY, which always arrives before any guild or
    /// interaction event. Needed to register commands.
    application_id: Arc<OnceLock<Id<ApplicationMarker>>>,
}

impl Bot {
    pub fn new(http: Arc<Client>, db: Database, jobs: Queue) -> Self {
        Self {
            http,
            db,
            jobs,
            application_id: Arc::default(),
        }
    }

    pub(crate) fn application_id(&self) -> Option<Id<ApplicationMarker>> {
        self.application_id.get().copied()
    }

    pub(crate) fn set_application_id(&self, id: Id<ApplicationMarker>) {
        // Resumes and reconnects deliver READY again, with the same id.
        let _ = self.application_id.set(id);
    }
}
