use super::{FriendPayload, LoadingBarId};
use crate::event::{
    CommandPayload, EventError, LoadingBar, LoadingBarType, ProcessPayloadType,
    ProfilePayloadType,
};
#[cfg(feature = "tauri")]
use crate::event::{
    InfoPayload, LoadingPayload, ProcessPayload, ProfilePayload,
    WarningPayload, WorldBackupPayload,
};
use futures::prelude::*;
use std::time::{Duration, Instant};
#[cfg(feature = "tauri")]
use tauri::{Emitter, Manager};
use uuid::Uuid;

#[cfg(feature = "cli")]
const CLI_PROGRESS_BAR_TOTAL: u64 = 1000;
const SPEED_SAMPLE_INTERVAL: Duration = Duration::from_millis(250);
const SPEED_SMOOTHING_FACTOR: f64 = 0.35;

fn smoothed_download_speed(
    previous: Option<f64>,
    transferred_bytes: u64,
    elapsed: Duration,
) -> f64 {
    let sampled_speed = transferred_bytes as f64 / elapsed.as_secs_f64();
    previous.map_or(sampled_speed, |previous| {
        previous * (1.0 - SPEED_SMOOTHING_FACTOR)
            + sampled_speed * SPEED_SMOOTHING_FACTOR
    })
}

/*
   Events are a way we can communicate with the Tauri frontend from the Rust backend.
   We include a feature flag for Tauri, so that we can compile this code without Tauri.

   To use events, we need to do the following:
    1) Make sure we are using the tauri feature flag
    2) Initialize the EventState with EventState::init() *before* initializing the theseus State
    3) Call emit_x functions to send events to the frontend
   For emit_loading() specifically, we need to initialize the loading bar with init_loading() first and pass the received loader in

   For example:
   pub async fn loading_function() -> crate::Result<()> {
        loading_function()).await;
   }

   pub async fn loading_function() -> crate::Result<()> {
       let loading_bar = init_loading(LoadingBarType::StateInit, 100.0, "Loading something long...").await;
       for i in 0..100 {
           emit_loading(&loading_bar, 1.0, None)?;
           tokio::time::sleep(Duration::from_millis(100)).await;
       }
   }
*/

/// Initialize a loading bar for use in emit_loading
/// This will generate a LoadingBarId, which is used to refer to the loading bar uniquely.
/// total is the total amount of work to be done- all emissions will be considered a fraction of this value (should be 1 or 100 for simplicity)
/// title is the title of the loading bar
/// The app will wait for this loading bar to finish before exiting, as it is considered safe.
pub async fn init_loading(
    bar_type: LoadingBarType,
    total: f64,
    title: &str,
) -> crate::Result<LoadingBarId> {
    let key = init_loading_unsafe(bar_type, total, title).await?;
    Ok(key)
}

/// An unsafe loading bar can be created without adding it to the SafeProcesses list,
/// meaning that the app won't ask to wait for it to finish before exiting.
pub async fn init_loading_unsafe(
    bar_type: LoadingBarType,
    total: f64,
    title: &str,
) -> crate::Result<LoadingBarId> {
    let event_state = crate::EventState::get()?;
    let key = LoadingBarId::new();

    event_state.loading_bars.insert(
        key.uuid(),
        LoadingBar {
            loading_bar_uuid: key.uuid(),
            message: title.to_string(),
            download_state: None,
            total,
            current: 0.0,
            downloaded_bytes: 0,
            bytes_per_second: None,
            last_sent: 0.0,
            speed_window_started: Instant::now(),
            speed_window_bytes: 0,
            bar_type,
            #[cfg(feature = "cli")]
            cli_progress_bar: {
                let pb = indicatif::ProgressBar::new(CLI_PROGRESS_BAR_TOTAL);

                pb.set_position(0);
                pb.set_style(
                    indicatif::ProgressStyle::default_bar()
                        .template(
                            "{spinner:.green} [{elapsed_precise}] [{bar:.lime/green}] {pos}/{len} {msg}",
                        ).unwrap()
                        .progress_chars("#>-"),
                );
                pb
            },
        },
    );
    // attempt an initial loading_emit event to the frontend
    emit_loading(&key, 0.0, None)?;
    Ok(key)
}

pub async fn init_or_edit_loading(
    id: Option<LoadingBarId>,
    bar_type: LoadingBarType,
    total: f64,
    title: &str,
) -> crate::Result<LoadingBarId> {
    if let Some(id) = id {
        edit_loading(&id, bar_type, total, title).await?;

        Ok(id)
    } else {
        init_loading(bar_type, total, title).await
    }
}

// Edits a loading bar's type
// This also resets the bar's current progress to 0
pub async fn edit_loading(
    id: &LoadingBarId,
    bar_type: LoadingBarType,
    total: f64,
    title: &str,
) -> crate::Result<()> {
    let event_state = crate::EventState::get()?;

    if let Some(mut bar) = event_state.loading_bars.get_mut(&id.uuid()) {
        bar.bar_type = bar_type;
        bar.total = total;
        bar.message = title.to_string();
        bar.current = 0.0;
        bar.downloaded_bytes = 0;
        bar.bytes_per_second = None;
        bar.last_sent = 0.0;
        bar.speed_window_started = Instant::now();
        bar.speed_window_bytes = 0;
        #[cfg(feature = "cli")]
        {
            bar.cli_progress_bar.reset(); // indicatif::ProgressBar::new(CLI_PROGRESS_BAR_TOTAL as u64);
        }
    };

    emit_loading(id, 0.0, None)?;
    Ok(())
}

// emit_loading emits a loading event to the frontend
// key refers to the loading bar to update
// increment refers to by what relative increment to the loading struct's total to update
// message is the message to display on the loading bar- if None, use the loading bar's default one
// By convention, fraction is the fraction of the progress bar that is filled
#[tracing::instrument(level = "debug")]
pub fn emit_loading(
    key: &LoadingBarId,
    increment_frac: f64,
    message: Option<&str>,
) -> crate::Result<()> {
    emit_loading_with_bytes(key, increment_frac, 0, message)
}

/// Updates a loading bar with both logical progress and actual transferred bytes.
/// Byte samples from concurrent downloads are aggregated into a smoothed speed.
#[tracing::instrument(level = "debug")]
pub fn emit_loading_with_bytes(
    key: &LoadingBarId,
    increment_frac: f64,
    transferred_bytes: u64,
    message: Option<&str>,
) -> crate::Result<()> {
    emit_loading_with_uuid(
        key.uuid(),
        increment_frac,
        transferred_bytes,
        message,
    )
}

// Download workers can outlive a paused caller; a UUID does not own/drop a bar.
pub(crate) fn emit_loading_with_uuid(
    key: Uuid,
    increment_frac: f64,
    transferred_bytes: u64,
    message: Option<&str>,
) -> crate::Result<()> {
    let event_state = crate::EventState::get()?;

    let Some(mut loading_bar) = event_state.loading_bars.get_mut(&key) else {
        return Err(EventError::NoLoadingBar(key).into());
    };

    // Tick up loading bar
    loading_bar.current = (loading_bar.current + increment_frac).max(0.0);
    let message_changed =
        message.is_some_and(|value| value != loading_bar.message);
    if let Some(message) = message {
        loading_bar.message = message.to_string();
    }

    let mut speed_sampled = false;
    if transferred_bytes > 0 {
        if loading_bar.downloaded_bytes == 0 {
            loading_bar.speed_window_started = Instant::now();
        }
        loading_bar.downloaded_bytes = loading_bar
            .downloaded_bytes
            .saturating_add(transferred_bytes);
        loading_bar.speed_window_bytes = loading_bar
            .speed_window_bytes
            .saturating_add(transferred_bytes);

        let elapsed = loading_bar.speed_window_started.elapsed();
        if elapsed >= SPEED_SAMPLE_INTERVAL {
            loading_bar.bytes_per_second = Some(smoothed_download_speed(
                loading_bar.bytes_per_second,
                loading_bar.speed_window_bytes,
                elapsed,
            ));
            loading_bar.speed_window_started = Instant::now();
            loading_bar.speed_window_bytes = 0;
            speed_sampled = true;
        }
    } else if message_changed {
        loading_bar.bytes_per_second = None;
        loading_bar.speed_window_started = Instant::now();
        loading_bar.speed_window_bytes = 0;
    }
    let display_frac = loading_bar.current / loading_bar.total;

    if f64::abs(display_frac - loading_bar.last_sent) > 0.005
        || message_changed
        || speed_sampled
    {
        // Emit event to indicatif progress bar
        #[cfg(feature = "cli")]
        {
            loading_bar.cli_progress_bar.set_message(
                message
                    .map(|x| x.to_string())
                    .unwrap_or(loading_bar.message.clone()),
            );
            loading_bar.cli_progress_bar.set_position(
                (display_frac * CLI_PROGRESS_BAR_TOTAL as f64).round() as u64,
            );
        }

        //Emit event to tauri
        #[cfg(feature = "tauri")]
        event_state
            .app
            .emit(
                "loading",
                LoadingPayload {
                    // Completion is emitted only when the owning bar is dropped.
                    // A retry or a final bookkeeping step must not look completed.
                    fraction: Some(display_frac.clamp(0.0, 1.0)),
                    message: loading_bar.message.clone(),
                    event: loading_bar.bar_type.clone(),
                    loader_uuid: loading_bar.loading_bar_uuid,
                    downloaded_bytes: loading_bar.downloaded_bytes,
                    bytes_per_second: loading_bar.bytes_per_second,
                },
            )
            .map_err(EventError::from)?;

        #[cfg(not(any(feature = "cli", feature = "tauri")))]
        let _ = message;

        loading_bar.last_sent = display_frac;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(feature = "tauri"))]
    #[tokio::test]
    async fn cloned_loading_bar_is_removed_only_after_last_owner() {
        let state = crate::EventState::init().await.unwrap();
        let bar =
            init_loading(LoadingBarType::LegacyDataMigration, 100.0, "test")
                .await
                .unwrap();
        let id = bar.uuid();
        let clone = bar.clone();
        drop(clone);
        tokio::task::yield_now().await;
        emit_loading(&bar, 20.0, None).unwrap();
        assert_eq!(state.loading_bars.get(&id).unwrap().current, 20.0);
        drop(bar);
        tokio::time::timeout(Duration::from_secs(2), async {
            while state.loading_bars.contains_key(&id) {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
    }

    #[test]
    fn download_speed_uses_all_bytes_in_the_window() {
        let speed = smoothed_download_speed(
            None,
            3 * 1024 * 1024,
            Duration::from_secs(3),
        );
        assert_eq!(speed, 1024.0 * 1024.0);
    }

    #[test]
    fn download_speed_smooths_new_samples() {
        let speed = smoothed_download_speed(
            Some(1024.0),
            3 * 1024,
            Duration::from_secs(1),
        );
        assert!((speed - 1740.8).abs() < f64::EPSILON * 2048.0);
    }
}

// emit_warning(message)
pub async fn emit_warning(message: &str) -> crate::Result<()> {
    #[cfg(feature = "tauri")]
    {
        let event_state = crate::EventState::get()?;
        event_state
            .app
            .emit(
                "warning",
                WarningPayload {
                    message: message.to_string(),
                },
            )
            .map_err(EventError::from)?;
    }
    tracing::warn!("{}", message);
    Ok(())
}

// This code is modified by AstralRinth
// emit_info(message)
pub async fn emit_info(message: &str) -> crate::Result<()> {
    #[cfg(feature = "tauri")]
    {
        let event_state = crate::EventState::get()?;
        event_state
            .app
            .emit(
                "info",
                InfoPayload {
                    message: message.to_string(),
                },
            )
            .map_err(EventError::from)?;
    }
    tracing::info!("{}", message);
    Ok(())
}

// emit_command(CommandPayload::Something { something })
// ie: installing a pack, opening an .mrpack, etc
// Generally used for url deep links and file opens that we want to handle in the frontend
pub async fn emit_command(command: CommandPayload) -> crate::Result<()> {
    tracing::debug!("Command: {}", serde_json::to_string(&command)?);
    #[cfg(feature = "tauri")]
    {
        let event_state = crate::EventState::get()?;
        event_state
            .app
            .emit("command", command)
            .map_err(EventError::from)?;

        if let Some(window) = event_state.app.get_window("main") {
            let _ = window.set_focus();
        }
    }
    Ok(())
}

// emit_process(uuid, pid, event, message)
#[allow(unused_variables)]
pub async fn emit_process(
    profile_path: &str,
    uuid: Uuid,
    event: ProcessPayloadType,
    message: &str,
    exit: Option<super::ProcessExit>,
) -> crate::Result<()> {
    #[cfg(feature = "tauri")]
    {
        let event_state = crate::EventState::get()?;
        event_state
            .app
            .emit(
                "process",
                ProcessPayload {
                    profile_path_id: profile_path.to_string(),
                    uuid,
                    event,
                    message: message.to_string(),
                    exit,
                },
            )
            .map_err(EventError::from)?;
    }
    Ok(())
}

// emit_profile(path, event)
#[allow(unused_variables)]
pub async fn emit_profile(
    profile_path_id: &str,
    event: ProfilePayloadType,
) -> crate::Result<()> {
    #[cfg(feature = "tauri")]
    {
        let event_state = crate::EventState::get()?;
        event_state
            .app
            .emit(
                "profile",
                ProfilePayload {
                    profile_path_id: profile_path_id.to_string(),
                    event,
                },
            )
            .map_err(EventError::from)?;
    }
    Ok(())
}

#[allow(unused_variables)]
pub async fn emit_world_backup(
    backup: crate::api::worlds::WorldBackupEvent,
) -> crate::Result<()> {
    #[cfg(feature = "tauri")]
    {
        let event_state = crate::EventState::get()?;
        event_state
            .app
            .emit("world_backup", WorldBackupPayload { backup })
            .map_err(EventError::from)?;
    }
    Ok(())
}

#[allow(unused_variables)]
pub async fn emit_friend(payload: FriendPayload) -> crate::Result<()> {
    #[cfg(feature = "tauri")]
    {
        let event_state = crate::EventState::get()?;
        event_state
            .app
            .emit("friend", payload)
            .map_err(EventError::from)?;
    }

    Ok(())
}

// loading_join! macro
// loading_join!(key: Option<&LoadingBarId>, total: f64, message: Option<&str>; task1, task2, task3...)
// This will submit a loading event with the given message for each task as they complete
// task1, task2, task3 are async tasks that you want to to join on await on
// Key is the key to use for which loading bar to submit these results to- a LoadingBarId. If None, it does nothing
// Total is the total amount of progress that the loading bar should take up by all futures in this (will be split evenly amongst them).
// If message is Some(t) you will overwrite this loading bar's message with a custom one
// For example, if you want the tasks to range as 0.1, 0.2, 0.3 (of the progress bar), you would do:
// loading_join!(loading_bar, 0.1; task1, task2, task3)
// This will await on each of the tasks, and as each completes, it will emit a loading event for 0.033, 0.066, 0.099, etc
// This should function as a drop-in replacement for tokio::try_join_all! in most cases- except the function *itself* calls ? rather than needing it.
#[macro_export]
macro_rules! count {
    () => (0usize);
    ( $x:tt $($xs:tt)* ) => (1usize + $crate::count!($($xs)*));
}
#[macro_export]
macro_rules! loading_join {
    ($key:expr, $total:expr, $message:expr; $($task:expr $(,)?)+) => {
        {
            let key = $key;
            let message : Option<&str> = $message;

            let num_futures = $crate::count!($($task)*);
            let increment = $total / num_futures as f64;


            paste::paste! {
                $( let [ <unique_name $task>] = {
                    {
                        let key = key.clone();
                        let message = message.clone();
                        async move {
                            let res = $task.await;
                            if let Some(key) = key {
                                $crate::event::emit::emit_loading(key, increment, message)?;
                            }
                            res
                        }
                    }
                };)+
            }

            paste::paste! {
                tokio::try_join! (
                    $( [ <unique_name $task>] ),+
                )
            }
        }
    };

}

// A drop in replacement to try_for_each_concurrent that emits loading events as it goes
// Key is the key to use for which loading bar- a LoadingBarId. If None, does nothing
// Total is the total amount of progress that the loading bar should take up by all futures in this (will be split evenly amongst them).
// If message is Some(t) you will overwrite this loading bar's message with a custom one
// num_futs is the number of futures that will be run, which is needed as we allow Iterator to be passed in, which doesn't have a size
#[tracing::instrument(skip(stream, f))]

pub async fn loading_try_for_each_concurrent<I, F, Fut, T>(
    stream: I,
    limit: Option<usize>,
    key: Option<&LoadingBarId>,
    total: f64,
    num_futs: usize, // num is in here as we allow Iterator to be passed in, which doesn't have a size
    message: Option<&str>,
    f: F,
) -> crate::Result<()>
where
    I: futures::TryStreamExt<Error = crate::Error> + TryStream<Ok = T>,
    F: FnMut(T) -> Fut + Send,
    Fut: Future<Output = crate::Result<()>> + Send,
    T: Send,
{
    let mut f = f;
    stream
        .try_for_each_concurrent(limit.or(Some(32)), |item| {
            let f = f(item);
            async move {
                f.await?;
                if let Some(key) = key {
                    emit_loading(key, total / (num_futs as f64), message)?;
                }
                Ok(())
            }
        })
        .await
}
