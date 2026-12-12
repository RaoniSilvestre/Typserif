use axum::{Router, routing::get};

use crate::http::origin_guard;
use crate::{AppState, compile, realtime};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/preview/document/{id}",
            get(compile::live::handlers::document_preview)
                .layer(axum::middleware::from_fn(origin_guard::same_origin_sockets)),
        )
        .route(
            "/preview/project/{id}",
            get(compile::live::handlers::project_preview)
                .layer(axum::middleware::from_fn(origin_guard::same_origin_sockets)),
        )
        .route(
            "/{id}",
            get(realtime::yjs::yjs_handler)
                .layer(axum::middleware::from_fn(origin_guard::same_origin_sockets)),
        )
}
