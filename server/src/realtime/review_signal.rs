use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::LazyLock;

use yrs::sync::awareness::AwarenessUpdateEntry;
use yrs::sync::{AwarenessUpdate, Message};
use yrs::updates::encoder::Encode;

use super::relay;
use crate::AppState;

static SIGNAL_CLIENT: LazyLock<u64> = LazyLock::new(|| u64::from(uuid::Uuid::new_v4().as_fields().0));
static SIGNAL_CLOCK: AtomicU32 = AtomicU32::new(1);

async fn open_rooms(state: &AppState, room_id: &str, project_id: Option<&str>) -> Vec<String> {
    let Some(project_id) = project_id else {
        return vec![room_id.to_string()];
    };
    let prefix = format!("project:{project_id}:");
    let mut rooms: Vec<String> = state.live_documents.lock().await.keys().filter(|room| room.starts_with(&prefix)).cloned().collect();
    if !rooms.iter().any(|room| room == room_id) {
        rooms.push(room_id.to_string());
    }
    rooms
}

pub async fn review_changed(state: &AppState, room_id: &str, project_id: Option<&str>) {
    let clock = SIGNAL_CLOCK.fetch_add(1, Ordering::Relaxed);
    let entry = AwarenessUpdateEntry { clock, json: format!("{{\"serverReviewVersion\":{clock}}}") };
    let frame = Message::Awareness(AwarenessUpdate { clients: HashMap::from([(*SIGNAL_CLIENT, entry)]) }).encode_v1();
    for room in open_rooms(state, room_id, project_id).await {
        relay::apply_remote_frame(state, &room, &frame).await;
        if state.cluster.is_enabled() {
            state.cluster.publish_room(&room, &frame);
        }
    }
}
