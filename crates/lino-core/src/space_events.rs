use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::db::SpaceRecord;
use crate::env::LinoSpaceKernelConfig;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum SpaceEventPayload {
    Created {
        space: SpaceRecord,
        kernel_config: LinoSpaceKernelConfig,
        proxy_pref: Value,
    },
    Updated {
        space: SpaceRecord,
        kernel_config: LinoSpaceKernelConfig,
        proxy_pref: Value,
    },
    Deleted {
        space_id: Uuid,
        is_ephemeral: bool,
        purge_profile_dir: bool,
        released_agent_tabs: usize,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceLifecycleEvent {
    pub seq: u64,
    pub timestamp: DateTime<Utc>,
    #[serde(flatten)]
    pub payload: SpaceEventPayload,
}

type SubscriberFn = Arc<dyn Fn(&SpaceLifecycleEvent) + Send + Sync>;

/// In-process real-time pub/sub event bus broadcasting Space hot-create, hot-update,
/// and hot-delete events from SQLite/CLI/MCP/UI to the C++20 CEF Host & React Shell.
#[derive(Default)]
pub struct SpaceEventBus {
    seq: AtomicU64,
    subscribers: Mutex<Vec<SubscriberFn>>,
    recent_events: Mutex<Vec<SpaceLifecycleEvent>>,
}

impl SpaceEventBus {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn subscribe<F>(&self, callback: F)
    where
        F: Fn(&SpaceLifecycleEvent) + Send + Sync + 'static,
    {
        self.subscribers.lock().unwrap().push(Arc::new(callback));
    }

    pub fn publish(&self, payload: SpaceEventPayload) -> SpaceLifecycleEvent {
        let event = SpaceLifecycleEvent {
            seq: self.seq.fetch_add(1, Ordering::SeqCst) + 1,
            timestamp: Utc::now(),
            payload,
        };

        {
            let mut recent = self.recent_events.lock().unwrap();
            recent.push(event.clone());
            if recent.len() > 128 {
                let drop_count = recent.len() - 128;
                recent.drain(0..drop_count);
            }
        }

        let subs: Vec<SubscriberFn> = self.subscribers.lock().unwrap().clone();
        for cb in subs {
            cb(&event);
        }
        event
    }

    pub fn events_since(&self, last_seq: u64) -> Vec<SpaceLifecycleEvent> {
        self.recent_events
            .lock()
            .unwrap()
            .iter()
            .filter(|e| e.seq > last_seq)
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adblock::SpacePrivacySettings;
    use crate::env::SpaceEnvironmentSettings;

    #[test]
    fn broadcasts_hot_create_update_delete_in_strict_order() {
        let bus = SpaceEventBus::new();
        let received = Arc::new(Mutex::new(Vec::<u64>::new()));
        let rx = Arc::clone(&received);
        bus.subscribe(move |ev| {
            rx.lock().unwrap().push(ev.seq);
        });

        let id = Uuid::new_v4();
        let now = Utc::now();
        let env = SpaceEnvironmentSettings::default_for_space(id);
        let kcfg = env.to_kernel_config(id, true, false);
        let rec = SpaceRecord {
            id,
            name: "HotSpace".into(),
            emoji: "⚡".into(),
            is_ephemeral: false,
            created_at: now,
            last_accessed_at: now,
            env_settings: env,
            privacy_settings: SpacePrivacySettings::default(),
        };

        let e1 = bus.publish(SpaceEventPayload::Created {
            space: rec.clone(),
            kernel_config: kcfg.clone(),
            proxy_pref: serde_json::json!({"mode": "system"}),
        });
        let e2 = bus.publish(SpaceEventPayload::Updated {
            space: rec,
            kernel_config: kcfg,
            proxy_pref: serde_json::json!({"mode": "system"}),
        });
        let e3 = bus.publish(SpaceEventPayload::Deleted {
            space_id: id,
            is_ephemeral: false,
            purge_profile_dir: true,
            released_agent_tabs: 2,
        });

        assert_eq!(*received.lock().unwrap(), vec![1, 2, 3]);
        assert_eq!(bus.events_since(e1.seq).len(), 2);
        assert_eq!(e2.seq, 2);
        assert_eq!(e3.seq, 3);
    }
}
