//! Per-operation pause/resume/cancel. Dropping the operation closes its network streams.
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::{future::Future, sync::LazyLock};
use tokio::sync::watch;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadState {
    Running,
    Paused,
    Cancelled,
}

tokio::task_local! {
    static ACTIVE: Vec<watch::Receiver<DownloadState>>;
}

pub(crate) fn active_controls() -> Vec<watch::Receiver<DownloadState>> {
    ACTIVE.try_with(Clone::clone).unwrap_or_default()
}

struct ControlEntry {
    sender: watch::Sender<DownloadState>,
    registrations: usize,
}

static CONTROLS: LazyLock<DashMap<Uuid, ControlEntry>> =
    LazyLock::new(DashMap::new);

pub fn states() -> std::collections::HashMap<Uuid, DownloadState> {
    CONTROLS
        .iter()
        .map(|entry| (*entry.key(), *entry.value().sender.borrow()))
        .collect()
}

pub fn set(id: Uuid, state: DownloadState) -> crate::Result<()> {
    let control = CONTROLS.get(&id).ok_or_else(|| {
        crate::ErrorKind::InputError(
            "Загрузка уже завершена или не поддерживает управление.".into(),
        )
    })?;
    control.sender.send_if_modified(|current| {
        if *current == DownloadState::Cancelled {
            return false;
        }
        *current = state;
        true
    });
    Ok(())
}

struct Registration {
    id: Uuid,
}
impl Drop for Registration {
    fn drop(&mut self) {
        // Parallel operations may share a bar ID; retain the sender until the
        // last subscriber exits. Entry locking makes the decrement/removal atomic.
        if let dashmap::mapref::entry::Entry::Occupied(mut entry) =
            CONTROLS.entry(self.id)
        {
            if entry.get().registrations == 1 {
                entry.remove();
            } else {
                entry.get_mut().registrations -= 1;
            }
        }
    }
}

pub async fn run<T>(
    id: Uuid,
    operation: impl Future<Output = crate::Result<T>>,
) -> crate::Result<T> {
    let mut receiver = match CONTROLS.entry(id) {
        dashmap::mapref::entry::Entry::Occupied(mut entry) => {
            let control = entry.get_mut();
            control.registrations += 1;
            control.sender.subscribe()
        }
        dashmap::mapref::entry::Entry::Vacant(entry) => {
            let (sender, receiver) = watch::channel(DownloadState::Running);
            entry.insert(ControlEntry {
                sender,
                registrations: 1,
            });
            receiver
        }
    };
    let _registration = Registration { id };
    let mut parents = active_controls();
    parents.push(receiver.clone());
    let operation = ACTIVE.scope(parents, operation);
    tokio::pin!(operation);
    loop {
        let state = *receiver.borrow_and_update();
        match state {
            DownloadState::Cancelled => return Err(crate::ErrorKind::InputError("Загрузка отменена. Уже установленные файлы сохранены; сборку можно восстановить.".into()).into()),
            DownloadState::Paused => {
                if receiver.changed().await.is_err() {
                    return Err(crate::ErrorKind::InputError("Загрузка отменена".into()).into());
                }
            }
            DownloadState::Running => tokio::select! {
                biased;
                changed = receiver.changed() => {
                    if changed.is_err() {
                        return Err(crate::ErrorKind::InputError("Загрузка отменена".into()).into());
                    }
                },
                result = &mut operation => return result,
            },
        }
    }
}

// An independently polled network attempt may hold a shared semaphore permit.
// Dropping the attempt on pause releases its request/permit, then resumes from
// the same file when every enclosing operation is running again.
pub(crate) async fn run_interruptible<T, F, Fut>(
    controls: &mut [watch::Receiver<DownloadState>],
    mut operation: F,
) -> crate::Result<T>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = crate::Result<T>>,
{
    async fn changed(controls: &mut [watch::Receiver<DownloadState>]) {
        if controls.is_empty() {
            std::future::pending::<()>().await;
        } else {
            let waiters: Vec<_> = controls
                .iter_mut()
                .map(|control| Box::pin(control.changed()))
                .collect();
            let _ = futures::future::select_all(waiters).await;
        }
    }

    loop {
        let mut paused = false;
        for control in controls.iter_mut() {
            if control.has_changed().is_err() {
                return Err(crate::ErrorKind::InputError(
                    "Загрузка отменена".into(),
                )
                .into());
            }
            match *control.borrow_and_update() {
                DownloadState::Cancelled => {
                    return Err(crate::ErrorKind::InputError(
                        "Загрузка отменена".into(),
                    )
                    .into());
                }
                DownloadState::Paused => paused = true,
                DownloadState::Running => {}
            }
        }
        if paused {
            changed(controls).await;
            continue;
        }
        tokio::select! {
            biased;
            _ = changed(controls) => {},
            result = operation() => return result,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    #[tokio::test]
    async fn pause_resume_cancel_and_independent_operations() {
        let id = Uuid::new_v4();
        let ticks = Arc::new(AtomicUsize::new(0));
        let counter = ticks.clone();
        let task = tokio::spawn(run(id, async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
                counter.fetch_add(1, Ordering::SeqCst);
            }
            #[allow(unreachable_code)]
            Ok(())
        }));
        while !states().contains_key(&id) {
            tokio::task::yield_now().await;
        }
        set(id, DownloadState::Paused).unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        let paused = ticks.load(Ordering::SeqCst);
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        assert_eq!(ticks.load(Ordering::SeqCst), paused);
        assert_eq!(run(Uuid::new_v4(), async { Ok(42) }).await.unwrap(), 42);
        set(id, DownloadState::Running).unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(2), async {
            while ticks.load(Ordering::SeqCst) == paused {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        set(id, DownloadState::Paused).unwrap();
        set(id, DownloadState::Cancelled).unwrap();
        assert!(task.await.unwrap().is_err());
        assert!(!states().contains_key(&id));
    }
    #[tokio::test]
    async fn shared_control_survives_first_operation_completion() {
        use tokio::sync::oneshot;
        let id = Uuid::new_v4();
        let (first_ready_tx, first_ready_rx) = oneshot::channel();
        let (finish_first_tx, finish_first_rx) = oneshot::channel();
        let first = tokio::spawn(run(id, async {
            first_ready_tx.send(()).unwrap();
            finish_first_rx.await.unwrap();
            Ok(())
        }));
        first_ready_rx.await.unwrap();
        let (second_ready_tx, second_ready_rx) = oneshot::channel();
        let (finish_second_tx, finish_second_rx) = oneshot::channel();
        let second = tokio::spawn(run(id, async {
            second_ready_tx.send(()).unwrap();
            finish_second_rx.await.unwrap();
            Ok(42)
        }));
        second_ready_rx.await.unwrap();
        finish_first_tx.send(()).unwrap();
        first.await.unwrap().unwrap();
        assert_eq!(states().get(&id), Some(&DownloadState::Running));
        set(id, DownloadState::Paused).unwrap();
        finish_second_tx.send(()).unwrap();
        set(id, DownloadState::Running).unwrap();
        assert_eq!(
            tokio::time::timeout(std::time::Duration::from_secs(2), second)
                .await
                .unwrap()
                .unwrap()
                .unwrap(),
            42
        );
        assert!(!states().contains_key(&id));
    }

    #[tokio::test]
    async fn cancel_during_metadata_preparation_prevents_download_and_commit() {
        let id = Uuid::new_v4();
        let (ready_tx, ready_rx) = tokio::sync::oneshot::channel();
        let (continue_tx, continue_rx) = tokio::sync::oneshot::channel::<()>();
        let reached_write = Arc::new(AtomicUsize::new(0));
        let reached_write_worker = reached_write.clone();
        let task = tokio::spawn(async move {
            run(id, async move {
                // Metadata lookup hasn't completed, so the file is untouched.
                ready_tx.send(()).unwrap();
                let _ = continue_rx.await;
                Ok(())
            })
            .await?;
            reached_write_worker.fetch_add(1, Ordering::SeqCst);
            Ok::<(), crate::Error>(())
        });
        ready_rx.await.unwrap();
        set(id, DownloadState::Cancelled).unwrap();
        assert!(
            tokio::time::timeout(std::time::Duration::from_secs(2), task)
                .await
                .unwrap()
                .unwrap()
                .is_err()
        );
        assert_eq!(reached_write.load(Ordering::SeqCst), 0);
        assert!(continue_tx.send(()).is_err());
        assert!(!states().contains_key(&id));
    }

    #[tokio::test]
    async fn failed_and_completed_operations_release_controls() {
        let id = Uuid::new_v4();
        assert!(
            run::<()>(id, async {
                Err(crate::ErrorKind::InputError("test".into()).into())
            })
            .await
            .is_err()
        );
        assert!(!states().contains_key(&id));
        assert!(set(id, DownloadState::Running).is_err());
    }
}
