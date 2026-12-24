//! Keep a failed installation retryable without restarting the launcher.
use crate::event::{ProfilePayloadType, emit::emit_profile};
use crate::state::ProfileInstallStage;
use dashmap::{DashMap, mapref::entry::Entry};
use sqlx::SqlitePool;
use std::{future::Future, sync::LazyLock};

static INSTALLS: LazyLock<DashMap<String, ()>> = LazyLock::new(DashMap::new);

tokio::task_local! {
    static INSTALL_PROFILE: String;
}

struct InstallLease(String);

impl InstallLease {
    fn acquire(path: &str) -> Option<Self> {
        match INSTALLS.entry(path.to_owned()) {
            Entry::Occupied(_) => None,
            Entry::Vacant(entry) => {
                entry.insert(());
                Some(Self(path.to_owned()))
            }
        }
    }
}

impl Drop for InstallLease {
    fn drop(&mut self) {
        INSTALLS.remove(&self.0);
    }
}

// Change only the stage, never upsert a stale profile snapshot or delete files.
// These are the same recovery transitions used after restarting the launcher.
async fn recover_stage(
    pool: &SqlitePool,
    path: &str,
) -> crate::Result<Option<ProfileInstallStage>> {
    use ProfileInstallStage::*;
    let stage: Option<String> = sqlx::query_scalar(
        "UPDATE profiles SET install_stage = CASE install_stage WHEN ? THEN ? WHEN ? THEN ? END
         WHERE path = ? AND install_stage IN (?, ?) RETURNING install_stage",
    )
    .bind(MinecraftInstalling.as_str())
    .bind(PackInstalled.as_str())
    .bind(PackInstalling.as_str())
    .bind(NotInstalled.as_str())
    .bind(path)
    .bind(MinecraftInstalling.as_str())
    .bind(PackInstalling.as_str())
    .fetch_optional(pool)
    .await?;
    Ok(stage.as_deref().map(ProfileInstallStage::from_str))
}

pub(crate) async fn recover_stale_install(
    pool: &SqlitePool,
    path: &str,
) -> crate::Result<Option<ProfileInstallStage>> {
    // Startup refresh can overlap an install started after the window opens.
    let Some(_lease) = InstallLease::acquire(path) else {
        return Ok(None);
    };
    recover_stage(pool, path).await
}

async fn run_with_pool<T>(
    pool: &SqlitePool,
    path: &str,
    operation: impl Future<Output = crate::Result<T>>,
) -> (crate::Result<T>, bool) {
    // Pack installation and Minecraft installation nest in the same task.
    // Their outermost owner handles the final stage and holds the lease.
    if INSTALL_PROFILE
        .try_with(|active| active == path)
        .unwrap_or(false)
    {
        return (operation.await, false);
    }
    let Some(_lease) = InstallLease::acquire(path) else {
        return (
            Err(crate::ErrorKind::InputError(
                "Установка этой сборки уже выполняется.".into(),
            )
            .into()),
            false,
        );
    };
    let result = INSTALL_PROFILE.scope(path.to_owned(), operation).await;
    let recovered = if result.is_err() {
        match recover_stage(pool, path).await {
            Ok(recovered) => recovered.is_some(),
            Err(error) => {
                tracing::warn!(%error, %path, "Could not reset failed installation stage");
                false
            }
        }
    } else {
        false
    };
    (result, recovered)
}

pub(crate) async fn run<T>(
    path: &str,
    operation: impl Future<Output = crate::Result<T>>,
) -> crate::Result<T> {
    let state = crate::State::get().await?;
    let (result, recovered) = run_with_pool(&state.pool, path, operation).await;
    if recovered {
        if let Err(error) = emit_profile(path, ProfilePayloadType::Edited).await
        {
            tracing::warn!(%error, %path, "Could not refresh failed installation status");
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;
    use tokio::sync::oneshot;

    async fn pool() -> SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::query("CREATE TABLE profiles(path TEXT PRIMARY KEY, install_stage TEXT NOT NULL, user_marker TEXT NOT NULL)")
            .execute(&pool).await.unwrap();
        pool
    }
    async fn insert(pool: &SqlitePool, path: &str, stage: ProfileInstallStage) {
        sqlx::query("INSERT INTO profiles VALUES(?, ?, 'keep-my-worlds')")
            .bind(path)
            .bind(stage.as_str())
            .execute(pool)
            .await
            .unwrap();
    }
    async fn stage(pool: &SqlitePool, path: &str) -> ProfileInstallStage {
        let (stage, marker): (String, String) = sqlx::query_as(
            "SELECT install_stage, user_marker FROM profiles WHERE path = ?",
        )
        .bind(path)
        .fetch_one(pool)
        .await
        .unwrap();
        assert_eq!(marker, "keep-my-worlds");
        ProfileInstallStage::from_str(&stage)
    }
    fn failure() -> crate::Error {
        crate::ErrorKind::InputError("test cancellation".into()).into()
    }

    #[tokio::test]
    async fn failure_recovers_the_same_stage_as_startup_without_deleting_data()
    {
        use ProfileInstallStage::*;
        let pool = pool().await;
        for (index, (before, after)) in [
            (MinecraftInstalling, PackInstalled),
            (PackInstalling, NotInstalled),
            (Installed, Installed),
        ]
        .into_iter()
        .enumerate()
        {
            let failed = format!("failed-{index}");
            let stale = format!("startup-{index}");
            insert(&pool, &failed, before).await;
            insert(&pool, &stale, before).await;
            let (result, recovered) = run_with_pool(&pool, &failed, async {
                Err::<(), _>(failure())
            })
            .await;
            assert!(result.is_err());
            assert_eq!(recovered, before != after);
            recover_stale_install(&pool, &stale).await.unwrap();
            assert_eq!(stage(&pool, &failed).await, after);
            assert_eq!(stage(&pool, &stale).await, after);
        }
    }

    #[tokio::test]
    async fn concurrent_retry_and_startup_cannot_reset_an_active_install() {
        use ProfileInstallStage::*;
        let pool = pool().await;
        let path = uuid::Uuid::new_v4().to_string();
        insert(&pool, &path, MinecraftInstalling).await;
        let worker_pool = pool.clone();
        let worker_path = path.clone();
        let (started_tx, started_rx) = oneshot::channel();
        let (finish_tx, finish_rx) = oneshot::channel();
        let worker = tokio::spawn(async move {
            run_with_pool(&worker_pool, &worker_path, async {
                // A nested installation may share the same profile/lease.
                let (nested, recovered) =
                    run_with_pool(&worker_pool, &worker_path, async { Ok(42) })
                        .await;
                assert_eq!(nested.unwrap(), 42);
                assert!(!recovered);
                started_tx.send(()).unwrap();
                finish_rx.await.unwrap();
                Err::<(), _>(failure())
            })
            .await
        });
        started_rx.await.unwrap();
        let (retry, recovered) = run_with_pool(&pool, &path, async {
            panic!("concurrent operation must not run");
            #[allow(unreachable_code)]
            Ok(())
        })
        .await;
        assert!(retry.is_err());
        assert!(!recovered);
        assert!(recover_stale_install(&pool, &path).await.unwrap().is_none());
        assert_eq!(stage(&pool, &path).await, MinecraftInstalling);
        finish_tx.send(()).unwrap();
        let (_, recovered) = worker.await.unwrap();
        assert!(recovered);
        assert_eq!(stage(&pool, &path).await, PackInstalled);
    }
}
