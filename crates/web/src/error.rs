use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use co_core::database::DbError;

/// Errors a handler can return. Each maps to a status code; the detail is
/// logged, never sent, so internals and secrets stay out of responses.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error(transparent)]
    Database(#[from] DbError),
    /// Nothing at this URL, or nothing this guild owns. Rails' `find` raising
    /// `RecordNotFound`.
    #[error("not found")]
    NotFound,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            AppError::Database(error) => {
                tracing::error!(%error, "database error");
                (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error").into_response()
            }
            AppError::NotFound => (StatusCode::NOT_FOUND, "Not Found").into_response(),
        }
    }
}
