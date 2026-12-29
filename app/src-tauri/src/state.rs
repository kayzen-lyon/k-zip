use crate::launch::Launch;
use kzip_api::Service;
use kzip_core::CancelToken;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// État partagé de la fenêtre : traitements en cours, demandes d'ouverture, service local.
#[derive(Default)]
pub struct App {
    jobs: Mutex<HashMap<String, CancelToken>>,
    launches: Mutex<Vec<Launch>>,
    service: Mutex<Option<Service>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl App {
    pub fn with(launch: Option<Launch>) -> Self {
        Self { launches: Mutex::new(launch.into_iter().collect()), ..Self::default() }
    }

    pub fn queue(&self, launch: Launch) {
        lock(&self.launches).push(launch);
    }

    pub fn take_launches(&self) -> Vec<Launch> {
        std::mem::take(&mut *lock(&self.launches))
    }

    pub fn begin(&self, job: &str) -> CancelToken {
        let token = CancelToken::default();
        lock(&self.jobs).insert(job.to_owned(), token.clone());
        token
    }

    pub fn end(&self, job: &str) {
        lock(&self.jobs).remove(job);
    }

    pub fn cancel(&self, job: &str) {
        if let Some(token) = lock(&self.jobs).get(job) {
            token.cancel();
        }
    }

    pub fn set_service(&self, service: Option<Service>) {
        *lock(&self.service) = service;
    }
}
