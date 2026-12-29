use kzip_core::CancelToken;
use kzip_security::Report;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const KEEP: Duration = Duration::from_secs(3600);
const MAX_JOBS: usize = 256;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum JobState {
    Running,
    Done { report: Box<Report> },
    Cancelled,
    Failed { error: String },
}

struct Job {
    state: JobState,
    cancel: CancelToken,
    changed: Instant,
}

#[derive(Default)]
pub struct Jobs(Mutex<HashMap<String, Job>>);

impl Jobs {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, Job>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Ouvre une analyse. `None` si trop d'analyses attendent déjà.
    pub fn start(&self, id: String) -> Option<CancelToken> {
        let mut jobs = self.lock();
        jobs.retain(|_, j| matches!(j.state, JobState::Running) || j.changed.elapsed() < KEEP);
        if jobs.len() >= MAX_JOBS {
            return None;
        }
        let cancel = CancelToken::default();
        jobs.insert(id, Job { state: JobState::Running, cancel: cancel.clone(), changed: Instant::now() });
        Some(cancel)
    }

    pub fn finish(&self, id: &str, state: JobState) {
        if let Some(job) = self.lock().get_mut(id) {
            *job = Job { state, cancel: job.cancel.clone(), changed: Instant::now() };
        }
    }

    pub fn get(&self, id: &str) -> Option<JobState> {
        self.lock().get(id).map(|j| j.state.clone())
    }

    pub fn cancel(&self, id: &str) -> bool {
        self.lock().get(id).map(|j| j.cancel.cancel()).is_some()
    }
}
