use crate::db::Database;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub struct AppState {
    pub db: Arc<Database>,
    pub sync_running: AtomicBool,
}

impl AppState {
    pub fn try_start_sync(&self) -> bool {
        !self
            .sync_running
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
    }

    pub fn finish_sync(&self) {
        self.sync_running.store(false, Ordering::SeqCst);
    }

    pub fn is_syncing(&self) -> bool {
        self.sync_running.load(Ordering::SeqCst)
    }
}
