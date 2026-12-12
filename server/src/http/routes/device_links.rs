use axum::{
    Router,
    routing::{delete, get, post},
};

use crate::{AppState, desktop};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/desktop-link-codes",
            post(desktop::link_codes::create_link_code),
        )
        .route("/devices", get(desktop::devices::list_devices))
        .route("/devices/{id}", delete(desktop::devices::revoke_device))
}
