use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

use super::problem::TextProblem;
use crate::api::access::{self, Needed};
use crate::api::authentication::ApiCaller;
use crate::api::read::{database_error, not_found};
use crate::compile::latex::is_drawing;
use crate::db::{sql, timestamp_now};
use crate::desktop::devices::{notify_devices, DeviceEvent};
use crate::drive::activity::{mark_document_edited, mark_project_edited, note_live_edit};
use crate::drive::projects::decode_text_blob;
use crate::drive::review_target::{project_of_file, ReviewTarget};
use crate::realtime::live_documents::{self, TextChange};
use crate::AppState;

const MAX_SAVE_ATTEMPTS: usize = 5;

pub struct TextItem {
    pub target: ReviewTarget,
    pub project_id: Option<String>,
    pub room_id: String,
    owner_id: String,
    stored: Option<Vec<u8>>,
    is_drawing: bool,
}

impl TextItem {
    pub async fn document(state: &AppState, caller: &ApiCaller, document_id: &str, needed: Needed) -> Result<Self, Response> {
        let document = access::document(state, caller, document_id, needed).await?;
        Ok(Self {
            stored: crate::drive::documents::stored_content(state, document_id).await,
            room_id: live_documents::document_room(document_id),
            target: ReviewTarget::Document { document_id: document_id.to_string() },
            project_id: None,
            is_drawing: is_drawing(&document),
            owner_id: document.owner_id,
        })
    }

    pub async fn project_file(state: &AppState, caller: &ApiCaller, project_id: &str, file_id: &str, needed: Needed) -> Result<Self, Response> {
        let project = access::project(state, caller, project_id, needed).await?;
        let (stored,) = sqlx::query_as::<_, (Option<Vec<u8>>,)>(sql("SELECT content FROM project_files WHERE id = $1 AND project_id = $2 AND kind = 'text'"))
            .bind(file_id)
            .bind(project_id)
            .fetch_optional(&state.db)
            .await
            .map_err(database_error)?
            .ok_or_else(|| not_found("Text file"))?;
        Ok(Self {
            stored,
            room_id: live_documents::project_file_room(project_id, file_id),
            target: ReviewTarget::ProjectFile { file_id: file_id.to_string() },
            project_id: Some(project_id.to_string()),
            is_drawing: false,
            owner_id: project.owner_id,
        })
    }

    pub async fn of_target(state: &AppState, caller: &ApiCaller, target: &ReviewTarget, needed: Needed) -> Result<Self, Response> {
        match target {
            ReviewTarget::Document { document_id } => Self::document(state, caller, document_id, needed).await,
            ReviewTarget::ProjectFile { file_id } => {
                let project_id = project_of_file(state, file_id).await.map_err(IntoResponse::into_response)?;
                Self::project_file(state, caller, &project_id, file_id, needed).await
            }
        }
    }

    pub fn id(&self) -> &str {
        self.target.id()
    }

    pub fn stored_bytes(&self) -> usize {
        self.stored.as_ref().map_or(0, Vec::len)
    }

    pub async fn current_state(&self, state: &AppState) -> Vec<u8> {
        if self.is_drawing {
            return Vec::new();
        }
        live_documents::current_state(state, &self.room_id, self.stored.as_deref()).await
    }

    pub async fn change(
        &self,
        state: &AppState,
        caller: &ApiCaller,
        added_bytes: usize,
        plan: impl Fn(&str) -> Result<Vec<TextChange>, TextProblem>,
    ) -> Result<String, Response> {
        if self.is_drawing {
            return Err((StatusCode::BAD_REQUEST, "Drawings cannot be changed as text").into_response());
        }
        crate::accounts::storage::ensure_room(state, &self.owner_id, added_bytes as i64).await.map_err(IntoResponse::into_response)?;
        let content = match live_documents::change_open_text(state, &self.room_id, &plan).await {
            Some(changed) => {
                let content = changed.map_err(IntoResponse::into_response)?;
                self.save_open(state, &content).await?;
                content
            }
            None => self.change_closed(state, &plan).await?,
        };
        note_live_edit(&self.room_id, &caller.user_id);
        self.announce(state, caller).await;
        Ok(decode_text_blob(&content))
    }

    async fn save_open(&self, state: &AppState, content: &[u8]) -> Result<(), Response> {
        let mut unsaved = content.to_vec();
        for _ in 0..MAX_SAVE_ATTEMPTS {
            let statement = match &self.project_id {
                Some(_) => "UPDATE project_files SET content = $1, updated_at = $2 WHERE id = $3",
                None => "UPDATE documents SET content = $1, updated_at = $2 WHERE id = $3",
            };
            sqlx::query(sql(statement))
                .bind(unsaved.clone())
                .bind(timestamp_now())
                .bind(self.id())
                .execute(&state.db)
                .await
                .map_err(database_error)?;
            let latest = live_documents::current_state(state, &self.room_id, Some(&unsaved)).await;
            if latest == unsaved {
                break;
            }
            unsaved = latest;
        }
        Ok(())
    }

    async fn change_closed(&self, state: &AppState, plan: impl Fn(&str) -> Result<Vec<TextChange>, TextProblem>) -> Result<Vec<u8>, Response> {
        let mut stored = self.stored.clone();
        for _ in 0..MAX_SAVE_ATTEMPTS {
            let content = live_documents::change_stored_text(stored.as_deref(), &plan).map_err(IntoResponse::into_response)?;
            if self.replace_stored(state, stored.as_deref(), &content).await? {
                live_documents::merge_into_open_document(state, &self.room_id, &content).await;
                return Ok(content);
            }
            stored = self.load_stored(state).await?;
        }
        Err((StatusCode::CONFLICT, "The text is being changed by someone else. Try again.").into_response())
    }

    async fn replace_stored(&self, state: &AppState, expected: Option<&[u8]>, content: &[u8]) -> Result<bool, Response> {
        let statement = match (&self.project_id, expected) {
            (Some(_), Some(_)) => "UPDATE project_files SET content = $1, updated_at = $2 WHERE id = $3 AND content = $4",
            (Some(_), None) => "UPDATE project_files SET content = $1, updated_at = $2 WHERE id = $3 AND content IS NULL",
            (None, Some(_)) => "UPDATE documents SET content = $1, updated_at = $2 WHERE id = $3 AND content = $4",
            (None, None) => "UPDATE documents SET content = $1, updated_at = $2 WHERE id = $3 AND content IS NULL",
        };
        let mut query = sqlx::query(sql(statement)).bind(content.to_vec()).bind(timestamp_now()).bind(self.id());
        if let Some(expected) = expected {
            query = query.bind(expected.to_vec());
        }
        let result = query.execute(&state.db).await.map_err(database_error)?;
        Ok(result.rows_affected() > 0)
    }

    async fn load_stored(&self, state: &AppState) -> Result<Option<Vec<u8>>, Response> {
        let statement = match &self.project_id {
            Some(_) => "SELECT content FROM project_files WHERE id = $1",
            None => "SELECT content FROM documents WHERE id = $1 AND deleted_at IS NULL",
        };
        sqlx::query_as::<_, (Option<Vec<u8>>,)>(sql(statement))
            .bind(self.id())
            .fetch_optional(&state.db)
            .await
            .map_err(database_error)?
            .map(|(content,)| content)
            .ok_or_else(|| not_found("Text"))
    }

    async fn announce(&self, state: &AppState, caller: &ApiCaller) {
        match &self.project_id {
            Some(project_id) => {
                mark_project_edited(state, project_id, Some(&caller.user_id)).await;
                notify_devices(state, &self.owner_id, DeviceEvent::project(project_id)).await;
            }
            None => {
                mark_document_edited(state, self.id(), Some(&caller.user_id)).await;
                notify_devices(state, &self.owner_id, DeviceEvent::document(self.id())).await;
            }
        }
    }
}
