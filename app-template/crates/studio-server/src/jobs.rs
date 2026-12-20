//! Cooperative background job runner with progress tracking and cancellation.
//!
//! Demonstrates the required adapter contract: every long-running local or
//! remote job reports progress, emits live SSE events, and can be cancelled
//! cleanly by the user.

use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use chrono::Utc;
use tokio::sync::{RwLock, broadcast};
use uuid::Uuid;

use crate::{
    error::AppError,
    models::{BackgroundJob, JobStatus, StartJobRequest, StudioEvent},
};

struct JobRecord {
    job: BackgroundJob,
    cancelled: Arc<AtomicBool>,
}

#[derive(Clone)]
pub struct JobManager {
    jobs: Arc<RwLock<HashMap<String, JobRecord>>>,
    events: broadcast::Sender<StudioEvent>,
}

impl JobManager {
    pub fn new(events: broadcast::Sender<StudioEvent>) -> Self {
        Self {
            jobs: Arc::new(RwLock::new(HashMap::new())),
            events,
        }
    }

    pub async fn list(&self) -> Vec<BackgroundJob> {
        let guard = self.jobs.read().await;
        let mut items: Vec<BackgroundJob> = guard.values().map(|r| r.job.clone()).collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        items
    }

    pub async fn start(&self, request: StartJobRequest) -> Result<BackgroundJob, AppError> {
        let label = request.label.trim().to_string();
        if label.is_empty() {
            return Err(AppError::BadRequest("Job label cannot be empty.".into()));
        }
        let steps = request.steps.clamp(1, 20);
        let now = Utc::now().to_rfc3339();
        let id = Uuid::now_v7().to_string();
        let cancelled = Arc::new(AtomicBool::new(false));

        let job = BackgroundJob {
            id: id.clone(),
            kind: request.kind,
            label,
            status: JobStatus::Running,
            progress: 0,
            message: format!("Step 0/{steps}"),
            created_at: now.clone(),
            updated_at: now,
        };

        {
            let mut guard = self.jobs.write().await;
            guard.insert(
                id.clone(),
                JobRecord {
                    job: job.clone(),
                    cancelled: cancelled.clone(),
                },
            );
        }

        let _ = self.events.send(StudioEvent::JobUpdated { job: job.clone() });

        let manager = self.clone();
        tokio::spawn(async move {
            for step in 1..=steps {
                tokio::time::sleep(Duration::from_millis(350)).await;
                if cancelled.load(Ordering::Relaxed) {
                    manager
                        .update_job(&id, JobStatus::Cancelled, None, "Cancelled by user".into())
                        .await;
                    return;
                }
                let progress = ((step as u16 * 100) / steps as u16) as u8;
                let status = if step == steps {
                    JobStatus::Completed
                } else {
                    JobStatus::Running
                };
                let message = if step == steps {
                    "Completed".into()
                } else {
                    format!("Step {step}/{steps}")
                };
                manager
                    .update_job(&id, status, Some(progress), message)
                    .await;
            }
        });

        Ok(job)
    }

    pub async fn cancel(&self, id: &str) -> Result<BackgroundJob, AppError> {
        let mut guard = self.jobs.write().await;
        let record = guard
            .get_mut(id)
            .ok_or_else(|| AppError::NotFound(format!("Job '{id}' was not found.")))?;

        record.cancelled.store(true, Ordering::Relaxed);
        if matches!(record.job.status, JobStatus::Queued | JobStatus::Running) {
            record.job.status = JobStatus::Cancelled;
            record.job.message = "Cancelled by user".into();
            record.job.updated_at = Utc::now().to_rfc3339();
            let _ = self.events.send(StudioEvent::JobUpdated {
                job: record.job.clone(),
            });
        }

        Ok(record.job.clone())
    }

    async fn update_job(&self, id: &str, status: JobStatus, progress: Option<u8>, message: String) {
        let mut guard = self.jobs.write().await;
        if let Some(record) = guard.get_mut(id) {
            if record.job.status == JobStatus::Cancelled && status != JobStatus::Cancelled {
                return;
            }
            record.job.status = status;
            if let Some(pct) = progress {
                record.job.progress = pct;
            }
            record.job.message = message;
            record.job.updated_at = Utc::now().to_rfc3339();
            let _ = self.events.send(StudioEvent::JobUpdated {
                job: record.job.clone(),
            });
        }
    }
}
