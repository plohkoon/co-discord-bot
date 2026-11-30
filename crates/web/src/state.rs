use std::sync::Arc;

use axum::extract::FromRef;
use co_core::database::Database;

use crate::assets::Assets;

/// Shared by every request. Cheap to clone: everything inside is a handle.
#[derive(Clone)]
pub struct AppState {
    pub db: Database,
    pub assets: Arc<Assets>,
}

impl FromRef<AppState> for Arc<Assets> {
    fn from_ref(state: &AppState) -> Self {
        state.assets.clone()
    }
}
