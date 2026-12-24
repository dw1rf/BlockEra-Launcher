use crate::data::ModLoader;
use crate::launcher::get_loader_version_from_profile;
use crate::profile::get_full_path;
use crate::server_address::{parse_server_address, resolve_server_address};
use crate::state::attached_world_data::AttachedWorldData;
use crate::state::{
    Profile, ProfileInstallStage, attached_world_data, server_join_log,
};
use crate::util::protocol_version::OLD_PROTOCOL_VERSIONS;
pub use crate::util::protocol_version::ProtocolVersion;
pub use crate::util::server_ping::{
    ServerGameProfile, ServerPlayers, ServerStatus, ServerVersion,
};
use crate::util::{io, server_ping};
use crate::{ErrorKind, Result, State, launcher};
use chrono::{DateTime, Local, TimeDelta, TimeZone, Utc};
use either::Either;
use enumset::{EnumSet, EnumSetType};
use fs4::tokio::AsyncFileExt;
use quartz_nbt::{NbtCompound, NbtTag};
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::cmp::Reverse;
use std::collections::HashSet;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, LazyLock,
    atomic::{AtomicBool, Ordering},
};
use tokio::sync::{Mutex, OwnedSemaphorePermit, Semaphore};
use tokio::task::JoinSet;
use url::Url;

const BACKUP_MANIFEST_PATH: &str = ".blockera-backup.json";
const BACKUP_FORMAT_VERSION: u32 = 2;
const MAX_RESTORE_ENTRIES: usize = 100_000;
const MAX_RESTORE_BYTES: u64 = 20 * 1024 * 1024 * 1024;

#[derive(Deserialize, Serialize, Debug, Clone, Copy, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum WorldBackupReason {
    Manual,
    Scheduled,
    PreUpdate,
    PreRepair,
    PreRestore,
}

impl WorldBackupReason {
    fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Scheduled => "scheduled",
            Self::PreUpdate => "pre_update",
            Self::PreRepair => "pre_repair",
            Self::PreRestore => "pre_restore",
        }
    }

    fn from_str(value: &str) -> Self {
        match value {
            "scheduled" => Self::Scheduled,
            "pre_update" => Self::PreUpdate,
            "pre_repair" => Self::PreRepair,
            "pre_restore" => Self::PreRestore,
            _ => Self::Manual,
        }
    }
}

#[derive(Deserialize, Serialize, Debug, Clone, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WorldBackupSettings {
    pub enabled: bool,
    pub interval_minutes: u32,
    pub retention_per_world: u32,
}

impl Default for WorldBackupSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            interval_minutes: 60,
            retention_per_world: 5,
        }
    }
}

#[derive(Deserialize, Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct WorldBackup {
    pub id: String,
    pub profile: String,
    pub world: String,
    pub created_at: DateTime<Utc>,
    pub size: u64,
    pub reason: WorldBackupReason,
    pub path: PathBuf,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
struct WorldBackupManifest {
    format_version: u32,
    profile: String,
    world: String,
    created_at: DateTime<Utc>,
    reason: WorldBackupReason,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct WorldBackupFailure {
    pub world: String,
    pub error: String,
}

#[derive(Deserialize, Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct BackupBatchResult {
    pub count: usize,
    pub total_bytes: u64,
    pub backups: Vec<WorldBackup>,
    pub failures: Vec<WorldBackupFailure>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct WorldBackupEvent {
    pub profile: String,
    pub world: String,
    pub state: WorldBackupEventState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "snake_case")]
pub enum WorldBackupEventState {
    Started,
    Completed,
    Cancelled,
    Deferred,
    Failed,
}

static BACKUP_SEMAPHORE: LazyLock<Arc<Semaphore>> =
    LazyLock::new(|| Arc::new(Semaphore::new(1)));
static MANUAL_BATCH_ACTIVE: AtomicBool = AtomicBool::new(false);
struct ManualBatchGuard;
impl Drop for ManualBatchGuard {
    fn drop(&mut self) {
        MANUAL_BATCH_ACTIVE.store(false, Ordering::Release);
    }
}
static AUTOMATIC_BACKUP: LazyLock<
    parking_lot::Mutex<Option<AutomaticBackupControl>>,
> = LazyLock::new(|| parking_lot::Mutex::new(None));

// Serialize destructive replacement with the actual Minecraft process spawn.
static LAUNCH_RESTORE: Mutex<()> = Mutex::const_new(());

pub(crate) async fn launch_restore_guard()
-> tokio::sync::MutexGuard<'static, ()> {
    LAUNCH_RESTORE.lock().await
}

struct AutomaticBackupRegistration {
    _completion: tokio::sync::watch::Sender<()>,
}
impl Drop for AutomaticBackupRegistration {
    fn drop(&mut self) {
        *AUTOMATIC_BACKUP.lock() = None;
    }
}

struct AutomaticBackupControl {
    cancelled: Arc<AtomicBool>,
    completion: tokio::sync::watch::Receiver<()>,
}

struct BackupOperationGuard {
    _permit: OwnedSemaphorePermit,
    lock_file: tokio::fs::File,
}

impl Drop for BackupOperationGuard {
    fn drop(&mut self) {
        let _ = self.lock_file.unlock();
    }
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct WorldWithProfile {
    pub profile: String,
    #[serde(flatten)]
    pub world: World,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct World {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_played: Option<DateTime<Utc>>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        with = "either::serde_untagged_optional"
    )]
    pub icon: Option<Either<PathBuf, Url>>,
    pub display_status: DisplayStatus,
    #[serde(flatten)]
    pub details: WorldDetails,
}

impl World {
    pub fn world_type(&self) -> WorldType {
        match self.details {
            WorldDetails::Singleplayer { .. } => WorldType::Singleplayer,
            WorldDetails::Server { .. } => WorldType::Server,
        }
    }

    pub fn world_id(&self) -> &str {
        match &self.details {
            WorldDetails::Singleplayer { path, .. } => path,
            WorldDetails::Server { address, .. } => address,
        }
    }
}

#[derive(
    Serialize, Deserialize, Debug, Copy, Clone, PartialEq, Eq, Hash, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum WorldType {
    #[default]
    Singleplayer,
    Server,
}

impl WorldType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Singleplayer => "singleplayer",
            Self::Server => "server",
        }
    }

    pub fn from_string(string: &str) -> Self {
        match string {
            "singleplayer" => Self::Singleplayer,
            "server" => Self::Server,
            _ => Self::Singleplayer,
        }
    }
}

#[derive(Deserialize, Serialize, EnumSetType, Debug, Default)]
#[serde(rename_all = "snake_case")]
#[enumset(serialize_repr = "list")]
pub enum DisplayStatus {
    #[default]
    Normal,
    Hidden,
    Favorite,
}

impl DisplayStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Hidden => "hidden",
            Self::Favorite => "favorite",
        }
    }

    pub fn from_string(string: &str) -> Self {
        match string {
            "normal" => Self::Normal,
            "hidden" => Self::Hidden,
            "favorite" => Self::Favorite,
            _ => Self::Normal,
        }
    }
}

#[derive(Deserialize, Serialize, Debug, Clone)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WorldDetails {
    Singleplayer {
        path: String,
        game_mode: SingleplayerGameMode,
        hardcore: bool,
        locked: bool,
    },
    Server {
        index: usize,
        address: String,
        pack_status: ServerPackStatus,
    },
}

#[derive(Deserialize, Serialize, Debug, Copy, Clone, Default)]
#[serde(rename_all = "snake_case")]
pub enum SingleplayerGameMode {
    #[default]
    Survival,
    Creative,
    Adventure,
    Spectator,
}

#[derive(Deserialize, Serialize, Debug, Copy, Clone, Default)]
#[serde(rename_all = "snake_case")]
pub enum ServerPackStatus {
    Enabled,
    Disabled,
    #[default]
    Prompt,
}

impl From<Option<bool>> for ServerPackStatus {
    fn from(value: Option<bool>) -> Self {
        match value {
            Some(true) => ServerPackStatus::Enabled,
            Some(false) => ServerPackStatus::Disabled,
            None => ServerPackStatus::Prompt,
        }
    }
}

impl From<ServerPackStatus> for Option<bool> {
    fn from(val: ServerPackStatus) -> Self {
        match val {
            ServerPackStatus::Enabled => Some(true),
            ServerPackStatus::Disabled => Some(false),
            ServerPackStatus::Prompt => None,
        }
    }
}

pub async fn get_recent_worlds(
    limit: usize,
    display_statuses: EnumSet<DisplayStatus>,
) -> Result<Vec<WorldWithProfile>> {
    let state = State::get().await?;
    let profiles_dir = state.directories.profiles_dir();

    let mut profiles = Profile::get_all(&state.pool).await?;
    profiles.sort_by_key(|x| Reverse(x.last_played));

    let mut result = Vec::with_capacity(limit);

    let mut least_recent_time = None;
    for profile in profiles {
        if result.len() >= limit && profile.last_played < least_recent_time {
            break;
        }
        let profile_path = &profile.path;
        let profile_dir = profiles_dir.join(profile_path);
        let profile_worlds =
            get_all_worlds_in_profile(profile_path, &profile_dir).await;
        if let Err(e) = profile_worlds {
            tracing::error!(
                "Failed to get worlds for profile {}: {}",
                profile_path,
                e
            );
            continue;
        }
        for world in profile_worlds? {
            let is_older = least_recent_time.is_none()
                || world.last_played < least_recent_time;
            if result.len() >= limit && is_older {
                continue;
            }
            if !display_statuses.contains(world.display_status) {
                continue;
            }
            if is_older {
                least_recent_time = world.last_played;
            }
            result.push(WorldWithProfile {
                profile: profile_path.clone(),
                world,
            });
        }
        if result.len() > limit {
            result.sort_by_key(|x| Reverse(x.world.last_played));
            result.truncate(limit);
        }
    }

    if result.len() <= limit {
        result.sort_by_key(|x| Reverse(x.world.last_played));
    }
    Ok(result)
}

pub async fn get_profile_worlds(profile_path: &str) -> Result<Vec<World>> {
    get_all_worlds_in_profile(profile_path, &get_full_path(profile_path).await?)
        .await
}

async fn get_all_worlds_in_profile(
    profile_path: &str,
    profile_dir: &Path,
) -> Result<Vec<World>> {
    let mut worlds = vec![];
    get_singleplayer_worlds_in_profile(profile_dir, &mut worlds).await?;
    get_server_worlds_in_profile(profile_path, profile_dir, &mut worlds)
        .await?;

    let state = State::get().await?;
    let attached_data =
        AttachedWorldData::get_all_for_instance(profile_path, &state.pool)
            .await?;
    if !attached_data.is_empty() {
        for world in &mut worlds {
            if let Some(data) = attached_data
                .get(&(world.world_type(), world.world_id().to_owned()))
            {
                attach_world_data_to_world(world, data);
            }
        }
    }

    Ok(worlds)
}

async fn get_singleplayer_worlds_in_profile(
    instance_dir: &Path,
    worlds: &mut Vec<World>,
) -> Result<()> {
    let saves_dir =
        crate::util::paths::checked_child(instance_dir, "saves", true)?;
    if !saves_dir.exists() {
        return Ok(());
    }
    let mut saves_dir = io::read_dir(saves_dir).await?;
    while let Some(world_dir) = saves_dir.next_entry().await? {
        let Ok(world_name) = world_dir.file_name().into_string() else {
            continue;
        };
        let Ok(world_path) = get_world_dir(instance_dir, &world_name) else {
            continue;
        };
        let Ok(level_dat_path) =
            crate::util::paths::checked_child(&world_path, "level.dat", true)
        else {
            continue;
        };
        if !level_dat_path.exists() {
            continue;
        }
        if let Ok(world) = read_singleplayer_world(world_path).await {
            worlds.push(world);
        }
    }

    Ok(())
}

pub async fn get_singleplayer_world(
    instance: &str,
    world: &str,
) -> Result<World> {
    let state = State::get().await?;
    let profile_path = get_full_path(instance).await?;
    let mut world =
        read_singleplayer_world(get_world_dir(&profile_path, world)?).await?;

    if let Some(data) = AttachedWorldData::get_for_world(
        instance,
        world.world_type(),
        world.world_id(),
        &state.pool,
    )
    .await?
    {
        attach_world_data_to_world(&mut world, &data);
    }
    Ok(world)
}

async fn read_singleplayer_world(world_path: PathBuf) -> Result<World> {
    if let Some(_lock) = try_get_world_session_lock(&world_path).await? {
        read_singleplayer_world_maybe_locked(world_path, false).await
    } else {
        read_singleplayer_world_maybe_locked(world_path, true).await
    }
}

async fn read_singleplayer_world_maybe_locked(
    world_path: PathBuf,
    locked: bool,
) -> Result<World> {
    #[derive(Deserialize, Debug)]
    #[serde(rename_all = "PascalCase")]
    struct LevelDataRoot {
        data: LevelData,
    }

    #[derive(Deserialize, Debug)]
    #[serde(rename_all = "PascalCase")]
    struct LevelData {
        #[serde(default)]
        level_name: String,
        #[serde(default)]
        last_played: i64,
        #[serde(default)]
        game_type: i32,
        #[serde(default, rename = "hardcore")]
        hardcore: bool,
    }

    let level_dat =
        crate::util::paths::checked_child(&world_path, "level.dat", false)?;
    let level_data = io::read(level_dat).await?;
    let level_data: LevelDataRoot = quartz_nbt::serde::deserialize(
        &level_data,
        quartz_nbt::io::Flavor::GzCompressed,
    )?
    .0;
    let level_data = level_data.data;

    let icon = Some(world_path.join("icon.png")).filter(|i| i.exists());

    let game_mode = match level_data.game_type {
        0 => SingleplayerGameMode::Survival,
        1 => SingleplayerGameMode::Creative,
        2 => SingleplayerGameMode::Adventure,
        3 => SingleplayerGameMode::Spectator,
        _ => SingleplayerGameMode::Survival,
    };

    Ok(World {
        name: level_data.level_name,
        last_played: Utc.timestamp_millis_opt(level_data.last_played).single(),
        icon: icon.map(Either::Left),
        display_status: DisplayStatus::Normal,
        details: WorldDetails::Singleplayer {
            path: world_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .to_string(),
            game_mode,
            hardcore: level_data.hardcore,
            locked,
        },
    })
}

async fn get_server_worlds_in_profile(
    profile_path: &str,
    instance_dir: &Path,
    worlds: &mut Vec<World>,
) -> Result<()> {
    let servers = servers_data::read(instance_dir).await?;
    if servers.is_empty() {
        return Ok(());
    }

    let state = State::get().await?;
    let join_log = server_join_log::get_joins(profile_path, &state.pool)
        .await
        .ok();

    let first_server_index = worlds.len();
    for (index, server) in servers.into_iter().enumerate() {
        if server.hidden {
            // TODO: Figure out whether we want to hide or show direct connect servers
            continue;
        }
        let world = World {
            name: server.name,
            last_played: join_log
                .as_ref()
                .and_then(|log| {
                    let (host, port) = parse_server_address(&server.ip).ok()?;
                    log.get(&(host.to_owned(), port))
                })
                .copied(),
            icon: server
                .icon
                .and_then(|icon| {
                    Url::parse(&format!("data:image/png;base64,{icon}")).ok()
                })
                .map(Either::Right),
            display_status: DisplayStatus::Normal,
            details: WorldDetails::Server {
                index,
                address: server.ip,
                pack_status: server.accept_textures.into(),
            },
        };
        worlds.push(world);
    }

    if let Some(join_log) = join_log {
        let mut futures = JoinSet::new();
        for (index, world) in worlds.iter().enumerate().skip(first_server_index)
        {
            // We can't check for the profile already having a last_played, in case the user joined
            // the target address directly more recently. This is often the case when using
            // quick-play before 1.20.
            if let WorldDetails::Server { address, .. } = &world.details
                && let Ok((host, port)) = parse_server_address(address)
            {
                let host = host.to_owned();
                futures.spawn(async move {
                    resolve_server_address(&host, port)
                        .await
                        .ok()
                        .map(|x| (index, x))
                });
            }
        }
        for (index, address) in futures.join_all().await.into_iter().flatten() {
            worlds[index].last_played = join_log.get(&address).copied();
        }
    }

    Ok(())
}

fn attach_world_data_to_world(world: &mut World, data: &AttachedWorldData) {
    world.display_status = data.display_status;
}

pub async fn set_world_display_status(
    instance: &str,
    world_type: WorldType,
    world_id: &str,
    display_status: DisplayStatus,
) -> Result<()> {
    let state = State::get().await?;
    attached_world_data::set_display_status(
        instance,
        world_type,
        world_id,
        display_status,
        &state.pool,
    )
    .await?;
    Ok(())
}

pub async fn rename_world(
    instance: &Path,
    world: &str,
    new_name: &str,
) -> Result<()> {
    let world = get_world_dir(instance, world)?;
    let level_dat_path =
        crate::util::paths::checked_child(&world, "level.dat", true)?;
    if !level_dat_path.exists() {
        return Ok(());
    }
    let _lock = get_world_session_lock(&world).await?;

    let level_data = io::read(&level_dat_path).await?;
    let (mut root_data, _) = quartz_nbt::io::read_nbt(
        &mut Cursor::new(level_data),
        quartz_nbt::io::Flavor::GzCompressed,
    )?;
    let data = root_data.get_mut::<_, &mut NbtCompound>("Data")?;

    data.insert(
        "LevelName",
        NbtTag::String(new_name.trim_ascii().to_string()),
    );

    let mut level_data = vec![];
    quartz_nbt::io::write_nbt(
        &mut level_data,
        None,
        &root_data,
        quartz_nbt::io::Flavor::GzCompressed,
    )?;
    io::write(level_dat_path, level_data).await?;
    Ok(())
}

pub async fn reset_world_icon(instance: &Path, world: &str) -> Result<()> {
    let world = get_world_dir(instance, world)?;
    let icon = crate::util::paths::checked_child(&world, "icon.png", true)?;
    if let Some(_lock) = try_get_world_session_lock(&world).await? {
        let _ = io::remove_file(icon).await;
    }
    Ok(())
}

fn validate_world_identifier(world: &str) -> Result<()> {
    crate::util::paths::validate_component(world)?;
    Ok(())
}

async fn acquire_backup_operation() -> Result<BackupOperationGuard> {
    let permit = Arc::clone(&BACKUP_SEMAPHORE)
        .acquire_owned()
        .await
        .map_err(|_| ErrorKind::OtherError("Backup worker stopped".into()))?;
    lock_backup_operation(permit).await
}

async fn try_acquire_backup_operation() -> Result<BackupOperationGuard> {
    let permit =
        Arc::clone(&BACKUP_SEMAPHORE)
            .try_acquire_owned()
            .map_err(|_| {
                ErrorKind::InputError(
                    "Another world backup is already running".into(),
                )
            })?;
    lock_backup_operation(permit).await
}

async fn lock_backup_operation(
    permit: OwnedSemaphorePermit,
) -> Result<BackupOperationGuard> {
    let state = State::get().await?;
    let lock_path = state.directories.settings_dir.join("world-backup.lock");
    let lock_file = tokio::fs::File::options()
        .create(true)
        .write(true)
        .truncate(false)
        .open(&lock_path)
        .await?;
    if !lock_file.try_lock_exclusive()? {
        return Err(ErrorKind::InputError(
            "Another world backup is already running".to_string(),
        )
        .into());
    }
    Ok(BackupOperationGuard {
        _permit: permit,
        lock_file,
    })
}

pub async fn cancel_automatic_world_backup() {
    let control = AUTOMATIC_BACKUP.lock().as_ref().map(|control| {
        (Arc::clone(&control.cancelled), control.completion.clone())
    });
    if let Some((cancelled, mut completion)) = control {
        cancelled.store(true, Ordering::Release);
        // Wait just for this automatic operation; another manual backup
        // queued on the global semaphore must not delay Minecraft launch.
        let _ = completion.changed().await;
    }
}

pub async fn backup_world(instance: &Path, world: &str) -> Result<u64> {
    let profile = instance
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let _operation = acquire_backup_operation().await?;
    let backup = backup_world_with_events(
        instance,
        profile,
        world,
        WorldBackupReason::Manual,
    )
    .await?;
    let settings = get_world_backup_settings().await?;
    prune_world_backups(
        instance,
        profile,
        world,
        settings.retention_per_world as usize,
    )
    .await?;
    Ok(backup.size)
}

fn verify_backup_archive(path: &Path, world: &str) -> Result<()> {
    let file = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        ErrorKind::InputError(format!("Backup archive is invalid: {error}"))
    })?;
    let manifest = {
        let mut entry =
            archive.by_name(BACKUP_MANIFEST_PATH).map_err(|_| {
                ErrorKind::InputError("Backup manifest is missing".to_string())
            })?;
        let mut value = String::new();
        std::io::Read::read_to_string(&mut entry, &mut value)?;
        serde_json::from_str::<WorldBackupManifest>(&value)?
    };
    if !matches!(manifest.format_version, 1 | BACKUP_FORMAT_VERSION)
        || manifest.world != world
    {
        return Err(ErrorKind::InputError(
            "Backup manifest does not match the world".to_string(),
        )
        .into());
    }

    let mut has_level_dat = false;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|error| {
            ErrorKind::InputError(format!(
                "Unable to verify backup entry: {error}"
            ))
        })?;
        if entry.name() == BACKUP_MANIFEST_PATH {
            continue;
        }
        let enclosed = entry.enclosed_name().ok_or_else(|| {
            ErrorKind::InputError("Backup contains an unsafe path".to_string())
        })?;
        let relative = enclosed.strip_prefix(world).map_err(|_| {
            ErrorKind::InputError(
                "Backup contains files for another world".to_string(),
            )
        })?;
        has_level_dat |= relative == Path::new("level.dat");
    }
    if !has_level_dat {
        return Err(ErrorKind::InputError(
            "Backup does not contain level.dat".to_string(),
        )
        .into());
    }
    Ok(())
}

fn write_backup_archive_sync(
    world_dir: &Path,
    part_path: &Path,
    profile: &str,
    world: &str,
    reason: WorldBackupReason,
    cancelled: Option<&AtomicBool>,
) -> Result<DateTime<Utc>> {
    let file = std::fs::File::create(part_path)?;
    let mut writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut pending = vec![world_dir.to_path_buf()];
    let mut buffer = vec![0_u8; 1024 * 1024];

    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(&directory)? {
            if cancelled.is_some_and(|flag| flag.load(Ordering::Acquire)) {
                return Err(ErrorKind::InputError(
                    "Automatic world backup was cancelled".to_string(),
                )
                .into());
            }
            let entry = entry?;
            let path = entry.path();
            if crate::util::paths::is_link(&entry.metadata()?)
                || entry.file_type()?.is_symlink()
            {
                return Err(ErrorKind::InputError(
                    "World backup contains a symbolic link".into(),
                )
                .into());
            }
            if entry.file_type()?.is_dir() {
                pending.push(path);
                continue;
            }
            if entry.file_name() == "session.lock" {
                continue;
            }
            let relative = path.strip_prefix(world_dir)?;
            let zip_name = format!(
                "{world}/{}",
                relative.display().to_string().replace('\\', "/")
            );
            writer.start_file(zip_name, options).map_err(|error| {
                ErrorKind::InputError(format!(
                    "Unable to write backup entry: {error}"
                ))
            })?;
            let mut source = std::fs::File::open(&path)?;
            loop {
                if cancelled.is_some_and(|flag| flag.load(Ordering::Acquire)) {
                    return Err(ErrorKind::InputError(
                        "Automatic world backup was cancelled".to_string(),
                    )
                    .into());
                }
                let read = source.read(&mut buffer)?;
                if read == 0 {
                    break;
                }
                writer.write_all(&buffer[..read])?;
            }
        }
    }

    let completed_at = Utc::now();
    let manifest = WorldBackupManifest {
        format_version: BACKUP_FORMAT_VERSION,
        profile: profile.to_string(),
        world: world.to_string(),
        created_at: completed_at,
        reason,
    };
    writer
        .start_file(BACKUP_MANIFEST_PATH, options)
        .map_err(|error| {
            ErrorKind::InputError(format!(
                "Unable to write backup manifest: {error}"
            ))
        })?;
    writer.write_all(&serde_json::to_vec(&manifest)?)?;
    writer
        .finish()
        .map_err(|error| {
            ErrorKind::InputError(format!(
                "Unable to finish backup archive: {error}"
            ))
        })?
        .sync_all()?;
    Ok(completed_at)
}

async fn backup_world_archive_locked(
    instance: &Path,
    profile: &str,
    world: &str,
    reason: WorldBackupReason,
    cancelled: Option<Arc<AtomicBool>>,
) -> Result<WorldBackup> {
    validate_world_identifier(world)?;
    let world_dir = get_world_dir(instance, world)?;
    let backups_dir = instance.join("backups");

    io::create_dir_all(&backups_dir).await?;

    let name_base = {
        // Milliseconds make successive live snapshots visibly distinct. The
        // availability suffix below remains the final collision guard.
        let formatted_time = Local::now().format("%Y-%m-%d_%H-%M-%S-%3f");
        format!("{formatted_time}_{world}")
    };
    let output_path =
        backups_dir.join(find_available_name(&backups_dir, &name_base, ".zip"));
    let part_path = backups_dir.join(format!(
        ".{}.{}.part",
        output_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("backup.zip"),
        uuid::Uuid::new_v4()
    ));
    let world_dir_for_writer = world_dir.clone();
    let part_path_for_writer = part_path.clone();
    let profile_for_writer = profile.to_string();
    let world_for_writer = world.to_string();
    let cancel_for_writer = cancelled.clone();
    let write_result = async {
        let created_at = tokio::task::spawn_blocking(move || {
            write_backup_archive_sync(
                &world_dir_for_writer,
                &part_path_for_writer,
                &profile_for_writer,
                &world_for_writer,
                reason,
                cancel_for_writer.as_deref(),
            )
        })
        .await??;
        let verify_path = part_path.clone();
        let verify_world = world.to_string();
        tokio::task::spawn_blocking(move || {
            verify_backup_archive(&verify_path, &verify_world)
        })
        .await??;
        if cancelled
            .as_ref()
            .is_some_and(|flag| flag.load(Ordering::Acquire))
        {
            return Err(ErrorKind::InputError(
                "Automatic world backup was cancelled".into(),
            )
            .into());
        }
        tokio::fs::rename(&part_path, &output_path).await?;
        Ok::<DateTime<Utc>, crate::Error>(created_at)
    }
    .await;

    let created_at = match write_result {
        Ok(created_at) => created_at,
        Err(error) => {
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(error);
        }
    };

    let backup = WorldBackup {
        id: output_path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        profile: profile.to_string(),
        world: world.to_string(),
        created_at,
        size: io::metadata(&output_path).await?.len(),
        reason,
        path: output_path,
    };
    if let Err(error) =
        upsert_backup_index(&backup, BACKUP_FORMAT_VERSION).await
    {
        let _ = tokio::fs::remove_file(&backup.path).await;
        return Err(error);
    }
    Ok(backup)
}

pub async fn backup_world_archive(
    instance: &Path,
    profile: &str,
    world: &str,
    reason: WorldBackupReason,
) -> Result<WorldBackup> {
    let _operation = acquire_backup_operation().await?;
    backup_world_with_events(instance, profile, world, reason).await
}

// The OS session lock is dependable for modern Java Edition releases.
// Older versions used timestamp-only session.lock files, and unknown/custom
// versions must not be assumed to implement the modern locking protocol.
fn known_modern_session_lock(game_version: &str) -> bool {
    let mut components = game_version.split('.');
    matches!(components.next(), Some("1"))
        && components
            .next()
            .and_then(|minor| minor.parse::<u32>().ok())
            .is_some_and(|minor| minor >= 20)
        && components.all(|component| component.parse::<u32>().is_ok())
}

async fn profile_supports_live_world_lock(profile: &str) -> Result<bool> {
    Ok(crate::api::profile::get(profile)
        .await?
        .is_some_and(|profile| {
            known_modern_session_lock(&profile.game_version)
        }))
}

async fn backup_world_with_events(
    instance: &Path,
    profile: &str,
    world: &str,
    reason: WorldBackupReason,
) -> Result<WorldBackup> {
    emit_backup_event(
        profile,
        world,
        WorldBackupEventState::Started,
        None,
        None,
    )
    .await;
    let result = async {
        if !profile_supports_live_world_lock(profile).await?
            && !crate::process::get_by_profile_path(profile).await?.is_empty()
        {
            return Err(ErrorKind::InputError("Закройте Minecraft перед резервным копированием миров этой версии.".into()).into());
        }
        let world_dir = get_world_dir(instance, world)?;
        let _session_lock = get_world_session_lock(&world_dir).await?;
        backup_world_archive_locked(instance, profile, world, reason, None)
            .await
    }
    .await;
    match &result {
        Ok(backup) => {
            emit_backup_event(
                profile,
                world,
                WorldBackupEventState::Completed,
                Some(backup.size),
                None,
            )
            .await;
        }
        Err(error) => {
            emit_backup_event(
                profile,
                world,
                WorldBackupEventState::Failed,
                None,
                Some(error.to_string()),
            )
            .await;
        }
    }
    result
}

async fn emit_backup_event(
    profile: &str,
    world: &str,
    state: WorldBackupEventState,
    size: Option<u64>,
    error: Option<String>,
) {
    let _ = crate::event::emit::emit_world_backup(WorldBackupEvent {
        profile: profile.to_string(),
        world: world.to_string(),
        state,
        size,
        error,
    })
    .await;
}

pub async fn get_world_backup_settings() -> Result<WorldBackupSettings> {
    let state = State::get().await?;
    let row = sqlx::query(
        "SELECT enabled, interval_minutes, retention_per_world FROM world_backup_settings WHERE id = 0",
    )
    .fetch_optional(&state.pool)
    .await?;
    let Some(row) = row else {
        return Ok(WorldBackupSettings::default());
    };
    Ok(WorldBackupSettings {
        enabled: row.try_get::<i64, _>("enabled")? != 0,
        interval_minutes: row.try_get::<i64, _>("interval_minutes")? as u32,
        retention_per_world: row.try_get::<i64, _>("retention_per_world")?
            as u32,
    })
}

pub async fn set_world_backup_settings(
    settings: WorldBackupSettings,
) -> Result<()> {
    if !(5..=10_080).contains(&settings.interval_minutes)
        || !(1..=100).contains(&settings.retention_per_world)
    {
        return Err(ErrorKind::InputError(
            "Invalid world backup settings".to_string(),
        )
        .into());
    }
    let state = State::get().await?;
    sqlx::query(
        "UPDATE world_backup_settings SET enabled = ?, interval_minutes = ?, retention_per_world = ? WHERE id = 0",
    )
    .bind(settings.enabled)
    .bind(settings.interval_minutes as i64)
    .bind(settings.retention_per_world as i64)
    .execute(&state.pool)
    .await?;
    Ok(())
}

fn read_backup_manifest(path: &Path) -> Option<WorldBackupManifest> {
    let file = std::fs::File::open(path).ok()?;
    let mut archive = zip::ZipArchive::new(file).ok()?;
    let manifest = archive.by_name(BACKUP_MANIFEST_PATH).ok()?;
    if manifest.size() > 64 * 1024 {
        return None;
    }
    serde_json::from_reader(manifest.take(64 * 1024)).ok()
}

fn indexed_backup_from_file(
    path: PathBuf,
    profile: &str,
) -> Option<WorldBackup> {
    static BACKUP_NAME: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^(?<date>\d{4}-\d{2}-\d{2}_\d{2}-\d{2}-\d{2}(?<millis>-\d{3})?)_(?<world>.+?)(?: \(\d+\))?\.zip$",
        )
        .expect("valid backup filename regex")
    });
    let id = path.file_name()?.to_string_lossy().into_owned();
    let metadata = std::fs::symlink_metadata(&path).ok()?;
    if !metadata.is_file() || crate::util::paths::is_link(&metadata) {
        return None;
    }
    // Read only ZIP metadata and a bounded manifest, not the archived world.
    if let Some(manifest) = read_backup_manifest(&path) {
        validate_world_identifier(&manifest.world).ok()?;
        return Some(WorldBackup {
            id,
            profile: profile.to_string(),
            world: manifest.world,
            created_at: manifest.created_at,
            size: metadata.len(),
            reason: manifest.reason,
            path,
        });
    }
    let captures = BACKUP_NAME.captures(&id)?;
    let world = captures.name("world")?.as_str().to_string();
    validate_world_identifier(&world).ok()?;
    // Live snapshots use milliseconds; older archives contain whole seconds.
    let date_format = if captures.name("millis").is_some() {
        "%Y-%m-%d_%H-%M-%S-%3f"
    } else {
        "%Y-%m-%d_%H-%M-%S"
    };
    let created_at = chrono::NaiveDateTime::parse_from_str(
        captures.name("date")?.as_str(),
        date_format,
    )
    .ok()
    .and_then(|value| Local.from_local_datetime(&value).single())
    .map(|value| value.with_timezone(&Utc))
    .or_else(|| metadata.modified().ok().map(DateTime::<Utc>::from))?;
    Some(WorldBackup {
        id,
        profile: profile.to_string(),
        world,
        created_at,
        size: metadata.len(),
        reason: WorldBackupReason::Manual,
        path,
    })
}

async fn upsert_backup_index(
    backup: &WorldBackup,
    format_version: u32,
) -> Result<()> {
    let state = State::get().await?;
    let conflict = if format_version == 0 {
        "DO NOTHING"
    } else {
        "DO UPDATE SET world = excluded.world, created_at = excluded.created_at, \
         size = excluded.size, reason = excluded.reason, format_version = excluded.format_version"
    };
    sqlx::query(&format!(
        "INSERT INTO world_backups (profile_path, id, world, created_at, size, reason, format_version) \
         VALUES (?, ?, ?, ?, ?, ?, ?) ON CONFLICT(profile_path, id) {conflict}"
    ))
    .bind(&backup.profile)
    .bind(&backup.id)
    .bind(&backup.world)
    .bind(backup.created_at.timestamp())
    .bind(backup.size as i64)
    .bind(backup.reason.as_str())
    .bind(format_version as i64)
    .execute(&state.pool)
    .await?;
    Ok(())
}

async fn remove_backup_index(profile: &str, id: &str) -> Result<()> {
    let state = State::get().await?;
    sqlx::query("DELETE FROM world_backups WHERE profile_path = ? AND id = ?")
        .bind(profile)
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(())
}

async fn reconcile_backup_index(instance: &Path, profile: &str) -> Result<()> {
    let backups_dir = instance.join("backups");
    let scan_profile = profile.to_string();
    let scanned = tokio::task::spawn_blocking(move || {
        let Ok(entries) = std::fs::read_dir(backups_dir) else {
            return Vec::new();
        };
        entries
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension().is_some_and(|extension| {
                    extension.eq_ignore_ascii_case("zip")
                })
            })
            .filter_map(|path| indexed_backup_from_file(path, &scan_profile))
            .collect::<Vec<_>>()
    })
    .await?;
    let present = scanned
        .iter()
        .map(|backup| backup.id.clone())
        .collect::<HashSet<_>>();
    for backup in &scanned {
        let path = backup.path.clone();
        let format = tokio::task::spawn_blocking(move || {
            read_backup_manifest(&path)
                .map_or(0, |manifest| manifest.format_version)
        })
        .await?;
        upsert_backup_index(backup, format).await?;
    }
    let state = State::get().await?;
    let rows =
        sqlx::query("SELECT id FROM world_backups WHERE profile_path = ?")
            .bind(profile)
            .fetch_all(&state.pool)
            .await?;
    for row in rows {
        let id: String = row.try_get("id")?;
        if !present.contains(&id) {
            remove_backup_index(profile, &id).await?;
        }
    }
    Ok(())
}

pub async fn list_world_backups(
    instance: &Path,
    profile: &str,
    world: Option<&str>,
) -> Result<Vec<WorldBackup>> {
    if let Some(world) = world {
        validate_world_identifier(world)?;
    }
    reconcile_backup_index(instance, profile).await?;
    let state = State::get().await?;
    let rows = if let Some(world) = world {
        sqlx::query(
            "SELECT id, world, created_at, size, reason FROM world_backups \
             WHERE profile_path = ? AND world = ? ORDER BY created_at DESC",
        )
        .bind(profile)
        .bind(world)
        .fetch_all(&state.pool)
        .await?
    } else {
        sqlx::query(
            "SELECT id, world, created_at, size, reason FROM world_backups \
             WHERE profile_path = ? ORDER BY created_at DESC",
        )
        .bind(profile)
        .fetch_all(&state.pool)
        .await?
    };
    rows.into_iter()
        .map(|row| {
            let id: String = row.try_get("id")?;
            let timestamp: i64 = row.try_get("created_at")?;
            let created_at =
                Utc.timestamp_opt(timestamp, 0).single().ok_or_else(|| {
                    ErrorKind::InputError(
                        "Backup index contains an invalid timestamp"
                            .to_string(),
                    )
                })?;
            Ok(WorldBackup {
                path: instance.join("backups").join(&id),
                id,
                profile: profile.to_string(),
                world: row.try_get("world")?,
                created_at,
                size: row.try_get::<i64, _>("size")? as u64,
                reason: WorldBackupReason::from_str(
                    row.try_get::<String, _>("reason")?.as_str(),
                ),
            })
        })
        .collect()
}

async fn prune_world_backups(
    instance: &Path,
    profile: &str,
    world: &str,
    retention: usize,
) -> Result<()> {
    let backups = list_world_backups(instance, profile, Some(world)).await?;
    for backup in backups.into_iter().skip(retention) {
        io::remove_file(&backup.path).await?;
        remove_backup_index(profile, &backup.id).await?;
    }
    Ok(())
}

pub async fn backup_profile_worlds(
    profile: &str,
    reason: WorldBackupReason,
) -> Result<BackupBatchResult> {
    if MANUAL_BATCH_ACTIVE
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err(ErrorKind::InputError(
            "A world backup batch is already running".into(),
        )
        .into());
    }
    let _batch = ManualBatchGuard;
    let _operation = acquire_backup_operation().await?;
    let instance = get_full_path(profile).await?;
    let settings = get_world_backup_settings().await?;
    let worlds = get_profile_worlds(profile).await?;
    let mut result = BackupBatchResult::default();

    for world in worlds {
        let WorldDetails::Singleplayer { path, .. } = world.details else {
            continue;
        };
        match backup_world_with_events(&instance, profile, &path, reason).await
        {
            Ok(backup) => {
                result.count += 1;
                result.total_bytes =
                    result.total_bytes.saturating_add(backup.size);
                result.backups.push(backup);
                if let Err(error) = prune_world_backups(
                    &instance,
                    profile,
                    &path,
                    settings.retention_per_world as usize,
                )
                .await
                {
                    result.failures.push(WorldBackupFailure {
                        world: world.name.clone(),
                        error: format!(
                            "Backup created, but cleanup failed: {error}"
                        ),
                    });
                }
            }
            Err(error) => result.failures.push(WorldBackupFailure {
                world: world.name,
                error: error.to_string(),
            }),
        }
    }
    Ok(result)
}

pub async fn delete_world_backup(profile: &str, backup_id: &str) -> Result<()> {
    validate_world_identifier(backup_id)?;
    let _operation = acquire_backup_operation().await?;
    let instance = get_full_path(profile).await?;
    let backup = list_world_backups(&instance, profile, None)
        .await?
        .into_iter()
        .find(|backup| backup.id == backup_id)
        .ok_or_else(|| {
            ErrorKind::InputError("Backup was not found".to_string())
        })?;
    io::remove_file(backup.path).await?;
    remove_backup_index(profile, backup_id).await?;
    Ok(())
}

fn restore_backup_sync(
    backup_path: &Path,
    saves_dir: &Path,
    world: &str,
    original_lock: Option<WorldSessionLock>,
) -> Result<()> {
    let file = std::fs::File::open(backup_path)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        ErrorKind::InputError(format!("Backup archive is invalid: {error}"))
    })?;
    if archive.is_empty() || archive.len() > MAX_RESTORE_ENTRIES {
        return Err(ErrorKind::InputError(
            "Backup archive has an invalid entry count".to_string(),
        )
        .into());
    }

    let restore_root = tempfile::Builder::new()
        .prefix(".blockera-restore-")
        .tempdir_in(saves_dir)?;
    let restore_world = restore_root.path().join(world);
    std::fs::create_dir_all(&restore_world)?;
    let mut unpacked = 0_u64;

    let extraction = (|| -> Result<()> {
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).map_err(|error| {
                ErrorKind::InputError(format!(
                    "Unable to read backup entry: {error}"
                ))
            })?;
            if entry.name() == BACKUP_MANIFEST_PATH {
                continue;
            }
            unpacked = unpacked.checked_add(entry.size()).ok_or_else(|| {
                ErrorKind::InputError("Backup size overflow".to_string())
            })?;
            if unpacked > MAX_RESTORE_BYTES {
                return Err(ErrorKind::InputError(
                    "Backup unpacked size exceeds the limit".to_string(),
                )
                .into());
            }
            let enclosed = entry.enclosed_name().ok_or_else(|| {
                ErrorKind::InputError(
                    "Backup contains an unsafe path".to_string(),
                )
            })?;
            let relative = enclosed.strip_prefix(world).map_err(|_| {
                ErrorKind::InputError(
                    "Backup contains files for another world".to_string(),
                )
            })?;
            if relative.as_os_str().is_empty() {
                continue;
            }
            let destination = restore_world.join(relative);
            if entry.is_dir() {
                std::fs::create_dir_all(&destination)?;
            } else {
                if let Some(parent) = destination.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let mut output = std::fs::File::create(&destination)?;
                std::io::copy(&mut entry, &mut output)?;
            }
        }
        if !restore_world.join("level.dat").is_file() {
            return Err(ErrorKind::InputError(
                "Backup does not contain level.dat".to_string(),
            )
            .into());
        }
        Ok(())
    })();
    if let Err(error) = extraction {
        return Err(error);
    }

    let current_world = saves_dir.join(world);
    let previous_world =
        saves_dir.join(format!(".blockera-previous-{}", uuid::Uuid::new_v4()));
    // The newly extracted world must be locked before it becomes visible.
    let Some(_new_lock) = lock_world_file_sync(&restore_world)? else {
        return Err(ErrorKind::InputError(
            "Unable to lock restored world".into(),
        )
        .into());
    };
    // A deleted world is installed only if it is still missing at replacement
    // time. Reserve its directory with an exclusive mkdir; never overwrite
    // a world another process has created in the meantime.
    let old_lock = if let Some(lock) = original_lock {
        lock
    } else {
        std::fs::create_dir(&current_world)?;
        lock_world_file_sync(&current_world)?.ok_or_else(|| {
            ErrorKind::InputError(
                "A new world is being opened during restore".into(),
            )
        })?
    };
    std::fs::rename(&current_world, &previous_world)?;
    if let Err(error) = std::fs::rename(&restore_world, &current_world) {
        if let Err(rollback) = std::fs::rename(&previous_world, &current_world)
        {
            tracing::error!(%rollback, previous = %previous_world.display(), "Restore rollback failed; original world preserved at this path");
        }
        return Err(error.into());
    }
    drop(old_lock);
    if let Err(error) = std::fs::remove_dir_all(&previous_world) {
        tracing::warn!(%error, previous = %previous_world.display(), "Restored; previous directory retained");
    }
    Ok(())
}

pub async fn restore_world_backup(
    profile: &str,
    backup_id: &str,
) -> Result<()> {
    validate_world_identifier(backup_id)?;
    let _launch_guard = launch_restore_guard().await;
    let _operation = acquire_backup_operation().await?;
    if !crate::process::get_by_profile_path(profile)
        .await?
        .is_empty()
    {
        return Err(ErrorKind::InputError(
            "Stop Minecraft before restoring a world".to_string(),
        )
        .into());
    }
    let instance = get_full_path(profile).await?;
    let backup = list_world_backups(&instance, profile, None)
        .await?
        .into_iter()
        .find(|backup| backup.id == backup_id)
        .ok_or_else(|| {
            ErrorKind::InputError("Backup was not found".to_string())
        })?;
    let world_dir = crate::util::paths::checked_child(
        &instance,
        &format!("saves/{}", backup.world),
        true,
    )?;
    let world_exists = world_dir.try_exists()?;
    let session_lock = if world_exists {
        Some(get_world_session_lock(&world_dir).await?)
    } else {
        None
    };
    emit_backup_event(
        profile,
        &backup.world,
        WorldBackupEventState::Started,
        None,
        None,
    )
    .await;
    let safety = if world_exists {
        match backup_world_archive_locked(
            &instance,
            profile,
            &backup.world,
            WorldBackupReason::PreRestore,
            None,
        )
        .await
        {
            Ok(safety) => Some(safety),
            Err(error) => {
                emit_backup_event(
                    profile,
                    &backup.world,
                    WorldBackupEventState::Failed,
                    None,
                    Some(error.to_string()),
                )
                .await;
                return Err(error);
            }
        }
    } else {
        None
    };
    let saves_dir = instance.join("saves");
    let world = backup.world.clone();
    let backup_path = backup.path.clone();
    tokio::fs::create_dir_all(&saves_dir).await?;
    let result = tokio::task::spawn_blocking(move || {
        // Keep the original world's lock alive during replacement on this worker.
        restore_backup_sync(&backup_path, &saves_dir, &world, session_lock)
    })
    .await?;
    if let Err(error) = &result {
        tracing::warn!(safety_backup = ?safety.as_ref().map(|backup| &backup.path), "World restore failed; safety backup was preserved");
        emit_backup_event(
            profile,
            &backup.world,
            WorldBackupEventState::Failed,
            None,
            Some(error.to_string()),
        )
        .await;
    } else {
        emit_backup_event(
            profile,
            &backup.world,
            WorldBackupEventState::Completed,
            safety.as_ref().map(|backup| backup.size),
            None,
        )
        .await;
        let settings = get_world_backup_settings().await?;
        prune_world_backups(
            &instance,
            profile,
            &backup.world,
            settings.retention_per_world as usize,
        )
        .await?;
    }
    result
}

pub async fn backup_worlds_while_session_is_running(
    profile: &str,
    process_id: uuid::Uuid,
    session_started_at: DateTime<Utc>,
) {
    let mut ticker =
        tokio::time::interval(tokio::time::Duration::from_secs(60));
    // interval ticks immediately once; only start checking after Minecraft has
    // had time to load and save the world at least once.
    ticker.tick().await;

    loop {
        ticker.tick().await;
        let Ok(state) = State::get().await else {
            break;
        };
        if state.process_manager.get(process_id).is_none() {
            break;
        }
        if let Err(error) = backup_due_worlds_for_session(
            profile,
            session_started_at,
            Some(process_id),
        )
        .await
        {
            tracing::warn!(
                profile,
                %error,
                "Automatic world backup during Minecraft session failed"
            );
        }
    }
}

pub async fn backup_due_worlds_after_session(
    profile: &str,
    session_started_at: DateTime<Utc>,
) -> Result<BackupBatchResult> {
    backup_due_worlds_for_session(profile, session_started_at, None).await
}

async fn backup_due_worlds_for_session(
    profile: &str,
    session_started_at: DateTime<Utc>,
    running_process: Option<uuid::Uuid>,
) -> Result<BackupBatchResult> {
    let require_stopped = running_process.is_none();
    let settings = get_world_backup_settings().await?;
    if !settings.enabled {
        return Ok(BackupBatchResult::default());
    }
    if require_stopped
        && !crate::process::get_by_profile_path(profile)
            .await?
            .is_empty()
    {
        return Ok(BackupBatchResult::default());
    }

    let instance = get_full_path(profile).await?;
    let launch_guard = launch_restore_guard().await;
    if let Some(process_id) = running_process
        && State::get()
            .await?
            .process_manager
            .get(process_id)
            .is_none()
    {
        return Ok(BackupBatchResult::default());
    }
    if require_stopped
        && !crate::process::get_by_profile_path(profile)
            .await?
            .is_empty()
    {
        return Ok(BackupBatchResult::default());
    }
    let operation = match try_acquire_backup_operation().await {
        Ok(operation) => operation,
        Err(error) => {
            tracing::info!(profile, %error, "Skipping automatic backup because another operation is active");
            return Ok(BackupBatchResult::default());
        }
    };
    let cancelled = Arc::new(AtomicBool::new(false));
    let (completion, completion_rx) = tokio::sync::watch::channel(());
    *AUTOMATIC_BACKUP.lock() = Some(AutomaticBackupControl {
        cancelled: Arc::clone(&cancelled),
        completion: completion_rx,
    });
    let _registration = AutomaticBackupRegistration {
        _completion: completion,
    };
    drop(launch_guard);
    let existing = list_world_backups(&instance, profile, None).await?;
    let worlds = get_profile_worlds(profile).await?;
    let cutoff =
        Utc::now() - TimeDelta::minutes(settings.interval_minutes as i64);
    let mut candidates = Vec::new();
    for world in worlds {
        let WorldDetails::Singleplayer { path, .. } = world.details else {
            continue;
        };
        let level_dat = instance.join("saves").join(&path).join("level.dat");
        let modified = match tokio::fs::metadata(&level_dat)
            .await
            .and_then(|metadata| metadata.modified())
        {
            Ok(modified) => DateTime::<Utc>::from(modified),
            Err(_) => continue,
        };
        if !world_changed_during_session(modified, session_started_at) {
            continue;
        }
        let last = existing
            .iter()
            .filter(|backup| backup.world == path)
            .map(|backup| backup.created_at)
            .max();
        if !backup_is_due(last, cutoff) {
            continue;
        }
        candidates.push((world.name, path));
    }

    if candidates.is_empty() {
        drop(_registration);
        drop(operation);
        return Ok(BackupBatchResult::default());
    }
    let live_lock_supported =
        require_stopped || profile_supports_live_world_lock(profile).await?;
    let mut batch = BackupBatchResult::default();
    for (world_name, path) in candidates {
        if cancelled.load(Ordering::Acquire) {
            break;
        }
        if !live_lock_supported {
            emit_backup_event(
                profile,
                &path,
                WorldBackupEventState::Deferred,
                None,
                None,
            )
            .await;
            continue;
        }
        // Minecraft owns session.lock while a world is open. Never publish
        // a piecemeal snapshot of mutable save data; retry after world/session exit.
        let world_dir = get_world_dir(&instance, &path)?;
        let Some(_session_lock) =
            try_get_world_session_lock(&world_dir).await?
        else {
            tracing::debug!(profile, world = %path, "Deferring backup of active world until it closes");
            emit_backup_event(
                profile,
                &path,
                WorldBackupEventState::Deferred,
                None,
                None,
            )
            .await;
            continue;
        };
        emit_backup_event(
            profile,
            &path,
            WorldBackupEventState::Started,
            None,
            None,
        )
        .await;
        match backup_world_archive_locked(
            &instance,
            profile,
            &path,
            WorldBackupReason::Scheduled,
            Some(Arc::clone(&cancelled)),
        )
        .await
        {
            Ok(backup) => {
                batch.count += 1;
                batch.total_bytes =
                    batch.total_bytes.saturating_add(backup.size);
                emit_backup_event(
                    profile,
                    &path,
                    WorldBackupEventState::Completed,
                    Some(backup.size),
                    None,
                )
                .await;
                batch.backups.push(backup);
                if let Err(error) = prune_world_backups(
                    &instance,
                    profile,
                    &path,
                    settings.retention_per_world as usize,
                )
                .await
                {
                    batch.failures.push(WorldBackupFailure {
                        world: world_name.clone(),
                        error: format!(
                            "Backup created, but cleanup failed: {error}"
                        ),
                    });
                }
            }
            Err(_error) if cancelled.load(Ordering::Acquire) => {
                emit_backup_event(
                    profile,
                    &path,
                    WorldBackupEventState::Cancelled,
                    None,
                    None,
                )
                .await;
            }
            Err(error) => {
                emit_backup_event(
                    profile,
                    &path,
                    WorldBackupEventState::Failed,
                    None,
                    Some(error.to_string()),
                )
                .await;
                batch.failures.push(WorldBackupFailure {
                    world: world_name,
                    error: error.to_string(),
                });
            }
        }
    }
    drop(_registration);
    drop(operation);
    Ok(batch)
}

fn world_changed_during_session(
    modified_at: DateTime<Utc>,
    session_started_at: DateTime<Utc>,
) -> bool {
    modified_at >= session_started_at
}

fn backup_is_due(
    last_successful: Option<DateTime<Utc>>,
    cutoff: DateTime<Utc>,
) -> bool {
    last_successful.is_none_or(|created_at| created_at <= cutoff)
}

fn find_available_name(dir: &Path, file_name: &str, extension: &str) -> String {
    static RESERVED_WINDOWS_FILENAMES: LazyLock<Regex> = LazyLock::new(|| {
        RegexBuilder::new(r#"^.*\.|(?:COM|CLOCK\$|CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])(?:\..*)?$"#)
            .case_insensitive(true)
            .build()
            .unwrap()
    });
    static COPY_COUNTER_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
        RegexBuilder::new(r#"^(?<name>.*) \((?<count>\d*)\)$"#)
            .case_insensitive(true)
            .unicode(true)
            .build()
            .unwrap()
    });

    let mut file_name = file_name.replace(
        [
            '/', '\n', '\r', '\t', '\0', '\x0c', '`', '?', '*', '\\', '<', '>',
            '|', '"', ':', '.', '/', '"',
        ],
        "_",
    );
    if RESERVED_WINDOWS_FILENAMES.is_match(&file_name) {
        file_name.insert(0, '_');
        file_name.push('_');
    }

    let mut count = 0;
    if let Some(find) = COPY_COUNTER_PATTERN.captures(&file_name) {
        count = find
            .name("count")
            .unwrap()
            .as_str()
            .parse::<i32>()
            .unwrap_or(0);
        let end = find.name("name").unwrap().end();
        drop(find);
        file_name.truncate(end);
    }

    if file_name.len() > 255 - extension.len() {
        file_name.truncate(255 - extension.len());
    }

    let mut current_attempt = file_name.clone();
    loop {
        if count != 0 {
            let with_count = format!(" ({count})");
            if file_name.len() > 255 - with_count.len() {
                current_attempt.truncate(255 - with_count.len());
            }
            current_attempt.push_str(&with_count);
        }

        current_attempt.push_str(extension);

        let result = dir.join(&current_attempt);
        if !result.exists() {
            return current_attempt;
        }

        count += 1;
        current_attempt.replace_range(..current_attempt.len(), &file_name);
    }
}

pub async fn delete_world(instance: &Path, world: &str) -> Result<()> {
    let world = get_world_dir(instance, world)?;
    let lock = get_world_session_lock(&world).await?;
    let lock_path = world.join("session.lock");

    let mut dir = io::read_dir(&world).await?;
    while let Some(entry) = dir.next_entry().await? {
        let path = entry.path();
        if entry.file_type().await?.is_dir() {
            io::remove_dir_all(path).await?;
            continue;
        }
        if path != lock_path {
            io::remove_file(path).await?;
        }
    }

    drop(lock);
    io::remove_file(lock_path).await?;
    io::remove_dir(world).await?;

    Ok(())
}

fn get_world_dir(instance: &Path, world: &str) -> Result<PathBuf> {
    validate_world_identifier(world)?;
    Ok(crate::util::paths::checked_child(
        instance,
        &format!("saves/{world}"),
        false,
    )?)
}

// Java's FileChannel uses POSIX record locks on Unix, not flock(2).
// The in-process registry also prevents a second descriptor on macOS from
// silently releasing an existing process-owned record lock when it closes.
static WORLD_LOCKS: LazyLock<parking_lot::Mutex<HashSet<PathBuf>>> =
    LazyLock::new(|| parking_lot::Mutex::new(HashSet::new()));

struct WorldSessionLock {
    file: Option<std::fs::File>,
    path: PathBuf,
}

impl Drop for WorldSessionLock {
    fn drop(&mut self) {
        drop(self.file.take());
        WORLD_LOCKS.lock().remove(&self.path);
    }
}

fn lock_world_file_sync(world: &Path) -> Result<Option<WorldSessionLock>> {
    let path = crate::util::paths::checked_child(world, "session.lock", true)?;
    let mut registry = WORLD_LOCKS.lock();
    if registry.contains(&path) {
        return Ok(None);
    }
    let file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(&path)?;
    #[cfg(unix)]
    let locked = {
        use std::os::fd::AsRawFd;
        // SAFETY: zero is a valid initialization of flock; all relevant
        // fields are assigned before fcntl receives a pointer to it.
        let mut flock: libc::flock = unsafe { std::mem::zeroed() };
        flock.l_type = libc::F_WRLCK as _;
        flock.l_whence = libc::SEEK_SET as _;
        flock.l_start = 0;
        flock.l_len = 0; // whole file, including any subsequently written bytes
        // SAFETY: file descriptor and pointer are valid for this call.
        let status =
            unsafe { libc::fcntl(file.as_raw_fd(), libc::F_SETLK, &flock) };
        if status == -1 {
            let error = std::io::Error::last_os_error();
            if matches!(
                error.raw_os_error(),
                Some(libc::EACCES) | Some(libc::EAGAIN)
            ) {
                false
            } else {
                return Err(error.into());
            }
        } else {
            true
        }
    };
    #[cfg(not(unix))]
    let locked = {
        use fs4::fs_std::FileExt;
        file.try_lock_exclusive()?
    };
    if !locked {
        return Ok(None);
    }
    registry.insert(path.clone());
    Ok(Some(WorldSessionLock {
        file: Some(file),
        path,
    }))
}

async fn get_world_session_lock(world: &Path) -> Result<WorldSessionLock> {
    try_get_world_session_lock(world).await?.ok_or_else(|| {
        io::IOError::IOPathError {
            source: std::io::Error::new(
                std::io::ErrorKind::ResourceBusy,
                "already locked by Minecraft or another backup",
            ),
            path: world.join("session.lock").to_string_lossy().into_owned(),
        }
        .into()
    })
}

async fn try_get_world_session_lock(
    world: &Path,
) -> Result<Option<WorldSessionLock>> {
    let world = world.to_path_buf();
    tokio::task::spawn_blocking(move || lock_world_file_sync(&world)).await?
}

pub async fn add_server_to_profile(
    profile_path: &Path,
    name: String,
    address: String,
    pack_status: ServerPackStatus,
) -> Result<usize> {
    let mut servers = servers_data::read(profile_path).await?;
    let insert_index = servers
        .iter()
        .position(|x| x.hidden)
        .unwrap_or(servers.len());
    servers.insert(
        insert_index,
        servers_data::ServerData {
            name,
            ip: address,
            accept_textures: pack_status.into(),
            hidden: false,
            icon: None,
        },
    );
    servers_data::write(profile_path, &servers).await?;
    Ok(insert_index)
}

pub async fn edit_server_in_profile(
    profile_path: &Path,
    index: usize,
    name: String,
    address: String,
    pack_status: ServerPackStatus,
) -> Result<()> {
    let mut servers = servers_data::read(profile_path).await?;
    let server =
        servers
            .get_mut(index)
            .filter(|x| !x.hidden)
            .ok_or_else(|| {
                ErrorKind::InputError(format!(
                    "No editable server at index {index}"
                ))
                .as_error()
            })?;
    server.name = name;
    server.ip = address;
    server.accept_textures = pack_status.into();
    servers_data::write(profile_path, &servers).await?;
    Ok(())
}

pub async fn remove_server_from_profile(
    profile_path: &Path,
    index: usize,
) -> Result<()> {
    let mut servers = servers_data::read(profile_path).await?;
    if servers.get(index).filter(|x| !x.hidden).is_none() {
        return Err(ErrorKind::InputError(format!(
            "No removable server at index {index}"
        ))
        .into());
    }
    servers.remove(index);
    servers_data::write(profile_path, &servers).await?;
    Ok(())
}

mod servers_data {
    use crate::Result;
    use crate::util::io;
    use serde::{Deserialize, Serialize};
    use std::path::Path;

    #[derive(Serialize, Deserialize, Debug, Clone)]
    #[serde(rename_all = "camelCase")]
    pub struct ServerData {
        #[serde(default)]
        pub hidden: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub icon: Option<String>,
        #[serde(default)]
        pub ip: String,
        #[serde(default)]
        pub name: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub accept_textures: Option<bool>,
    }

    pub async fn read(instance_dir: &Path) -> Result<Vec<ServerData>> {
        #[derive(Deserialize, Debug)]
        struct ServersData {
            #[serde(default)]
            servers: Vec<ServerData>,
        }

        let servers_dat_path = instance_dir.join("servers.dat");
        if !servers_dat_path.exists() {
            return Ok(vec![]);
        }
        let servers_data = io::read(servers_dat_path).await?;
        let servers_data: ServersData = quartz_nbt::serde::deserialize(
            &servers_data,
            quartz_nbt::io::Flavor::Uncompressed,
        )?
        .0;
        Ok(servers_data.servers)
    }

    pub async fn write(
        instance_dir: &Path,
        servers: &[ServerData],
    ) -> Result<()> {
        #[derive(Serialize, Debug)]
        struct ServersData<'a> {
            servers: &'a [ServerData],
        }

        let servers_dat_path = instance_dir.join("servers.dat");
        let data = quartz_nbt::serde::serialize(
            &ServersData { servers },
            None,
            quartz_nbt::io::Flavor::Uncompressed,
        )?;
        io::write(servers_dat_path, data).await?;
        Ok(())
    }
}

pub async fn get_profile_protocol_version(
    profile: &str,
) -> Result<Option<ProtocolVersion>> {
    let mut profile = super::profile::get(profile).await?.ok_or_else(|| {
        ErrorKind::UnmanagedProfileError(format!(
            "Could not find profile {profile}"
        ))
    })?;
    if profile.install_stage != ProfileInstallStage::Installed {
        return Ok(None);
    }

    if let Some(protocol_version) = profile.protocol_version {
        return Ok(Some(ProtocolVersion::modern(protocol_version)));
    }
    if let Some(protocol_version) =
        OLD_PROTOCOL_VERSIONS.get(&profile.game_version)
    {
        return Ok(Some(*protocol_version));
    }

    let minecraft = crate::api::metadata::get_minecraft_versions().await?;
    let version_index = minecraft
        .versions
        .iter()
        .position(|it| it.id == profile.game_version)
        .ok_or(ErrorKind::LauncherError(format!(
            "Invalid game version: {}",
            profile.game_version
        )))?;
    let version = &minecraft.versions[version_index];

    let loader_version = get_loader_version_from_profile(
        &profile.game_version,
        profile.loader,
        profile.loader_version.as_deref(),
    )
    .await?;
    if profile.loader != ModLoader::Vanilla && loader_version.is_none() {
        return Ok(None);
    }

    let version_jar =
        loader_version.as_ref().map_or(version.id.clone(), |it| {
            format!("{}-{}", version.id.clone(), it.id.clone())
        });

    let state = State::get().await?;
    let client_path = state
        .directories
        .version_dir(&version_jar)
        .join(format!("{version_jar}.jar"));

    if !client_path.exists() {
        return Ok(None);
    }

    let version = launcher::read_protocol_version_from_jar(client_path).await?;
    if version.is_some() {
        profile.protocol_version = version;
        profile.upsert(&state.pool).await?;
    }
    Ok(version.map(ProtocolVersion::modern))
}

pub async fn get_server_status(
    address: &str,
    protocol_version: Option<ProtocolVersion>,
) -> Result<ServerStatus> {
    let (original_host, original_port) = parse_server_address(address)?;
    let (host, port) =
        resolve_server_address(original_host, original_port).await?;
    tracing::debug!(
        "Pinging {address} with protocol version {protocol_version:?}"
    );
    server_ping::get_server_status(
        &(&host as &str, port),
        (original_host, original_port),
        protocol_version,
    )
    .await
}

#[cfg(test)]
mod backup_tests {
    use super::{
        WorldBackupReason, backup_is_due, find_available_name,
        indexed_backup_from_file, restore_backup_sync,
        validate_world_identifier, world_changed_during_session,
        write_backup_archive_sync,
    };
    use chrono::{Local, NaiveDateTime, TimeDelta, TimeZone, Timelike, Utc};
    use std::io::{Read, Write};
    use std::sync::atomic::AtomicBool;

    #[test]
    fn world_and_backup_identifiers_cannot_escape_the_profile() {
        assert!(validate_world_identifier("My World").is_ok());
        assert!(validate_world_identifier("backup.zip").is_ok());
        assert!(validate_world_identifier("../world").is_err());
        assert!(validate_world_identifier("nested/world").is_err());
        assert!(validate_world_identifier("C:\\world").is_err());
    }

    #[test]
    fn legacy_backup_index_uses_filename_and_file_metadata_without_opening_zip()
    {
        let temp = tempfile::tempdir().expect("temp dir");
        let path = temp.path().join("2026-08-10_18-11-00_Big World.zip");
        let file = std::fs::File::create(&path).expect("create marker");
        file.set_len(2 * 1024 * 1024 * 1024)
            .expect("create sparse corrupt archive");

        let backup = indexed_backup_from_file(path, "industrial-era")
            .expect("indexed backup");
        assert_eq!(backup.world, "Big World");
        assert_eq!(backup.profile, "industrial-era");
        assert_eq!(backup.size, 2 * 1024 * 1024 * 1024);
        assert_eq!(backup.reason, WorldBackupReason::Manual);
    }

    #[test]
    fn backup_manifest_wins_over_sanitized_or_renamed_filename() {
        let temp = tempfile::tempdir().unwrap();
        let world_dir = temp.path().join("My.World");
        std::fs::create_dir(&world_dir).unwrap();
        std::fs::write(world_dir.join("level.dat"), b"level").unwrap();
        let archive = temp.path().join("renamed archive.zip");
        let timestamp = write_backup_archive_sync(
            &world_dir,
            &archive,
            "profile",
            "My.World",
            WorldBackupReason::Scheduled,
            None,
        )
        .unwrap();
        let backup = indexed_backup_from_file(archive, "profile").unwrap();
        assert_eq!(backup.world, "My.World");
        assert_eq!(backup.reason, WorldBackupReason::Scheduled);
        assert_eq!(backup.created_at, timestamp);
    }

    #[test]
    fn restore_recovers_deleted_world() {
        let temp = tempfile::tempdir().unwrap();
        let original = temp.path().join("Deleted.World");
        std::fs::create_dir(&original).unwrap();
        std::fs::write(original.join("level.dat"), b"world").unwrap();
        let archive = temp.path().join("backup.zip");
        write_backup_archive_sync(
            &original,
            &archive,
            "profile",
            "Deleted.World",
            WorldBackupReason::Manual,
            None,
        )
        .unwrap();
        let saves = temp.path().join("saves");
        std::fs::create_dir(&saves).unwrap();
        restore_backup_sync(&archive, &saves, "Deleted.World", None).unwrap();
        assert_eq!(
            std::fs::read(saves.join("Deleted.World/level.dat")).unwrap(),
            b"world"
        );
    }

    #[test]
    fn legacy_and_unknown_clients_are_not_assumed_safe_for_live_backups() {
        for version in [
            "1.7.10",
            "1.12.2",
            "1.19.4",
            "23w05a",
            "1.21.11-pre1",
            "unknown",
        ] {
            assert!(!super::known_modern_session_lock(version));
        }
        for version in ["1.20", "1.20.1", "1.21.5", "1.21.11"] {
            assert!(super::known_modern_session_lock(version));
        }
    }

    #[test]
    fn world_session_lock_prevents_two_launcher_operations() {
        let temp = tempfile::tempdir().unwrap();
        let lock = super::lock_world_file_sync(temp.path()).unwrap().unwrap();
        assert!(super::lock_world_file_sync(temp.path()).unwrap().is_none());
        drop(lock);
        assert!(super::lock_world_file_sync(temp.path()).unwrap().is_some());
    }

    #[cfg(unix)]
    #[test]
    fn posix_world_session_lock_is_visible_to_external_process() {
        use std::process::Command;
        let temp = tempfile::tempdir().unwrap();
        let lock = super::lock_world_file_sync(temp.path()).unwrap().unwrap();
        // Python lockf uses the same POSIX byte-range locking as Java FileChannel.
        let result = Command::new("python3")
            .args([
                "-c",
                r#"
import fcntl, sys
with open(sys.argv[1], 'r+b') as f:
    try:
        fcntl.lockf(f, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        sys.exit(0)
    sys.exit(1)
"#,
            ])
            .arg(temp.path().join("session.lock"))
            .status();
        if let Ok(status) = result {
            assert!(status.success());
        }
        drop(lock);
    }

    #[test]
    fn backup_index_recognizes_writer_timestamps_and_unicode_worlds() {
        let temp = tempfile::tempdir().expect("temp dir");
        for (filename, world, millis) in [
            ("2026-11-10_18-11-00-451_Новый мир.zip", "Новый мир", 451),
            (
                "2026-11-10_18-11-00-007_World_name (2).zip",
                "World_name",
                7,
            ),
            ("2026-11-10_18-11-00-000_World.zip", "World", 0),
            ("2026-11-10_18-11-00_Старый мир.zip", "Старый мир", 0),
        ] {
            let path = temp.path().join(filename);
            std::fs::write(&path, b"fixture").expect("write fixture");
            let backup = indexed_backup_from_file(path, "profile")
                .unwrap_or_else(|| panic!("failed to index {filename}"));
            let expected = NaiveDateTime::parse_from_str(
                "2026-11-10_18-11-00",
                "%Y-%m-%d_%H-%M-%S",
            )
            .unwrap()
            .with_nanosecond(millis * 1_000_000)
            .unwrap();
            assert_eq!(backup.world, world);
            assert_eq!(
                backup.created_at,
                Local
                    .from_local_datetime(&expected)
                    .single()
                    .expect("unambiguous fixture date")
                    .with_timezone(&Utc)
            );
            assert_eq!(backup.created_at.timestamp_subsec_millis(), millis);
        }
    }

    #[test]
    fn backup_index_ignores_incomplete_archives_and_invalid_fractions() {
        let temp = tempfile::tempdir().expect("temp dir");
        for filename in [
            ".2026-11-10_18-11-00-451_Новый мир.zip.id.part",
            "2026-11-10_18-11-00-451_World.zip.part",
            "2026-11-10_18-11-00-45_World.zip",
            "2026-11-10_18-11-00-4512_World.zip",
        ] {
            let path = temp.path().join(filename);
            std::fs::write(&path, b"fixture").expect("write fixture");
            assert!(
                indexed_backup_from_file(path, "profile").is_none(),
                "{filename}"
            );
        }
    }

    #[test]
    fn session_filter_only_accepts_worlds_modified_after_launch() {
        let started = Utc::now();
        assert!(!world_changed_during_session(
            started - TimeDelta::seconds(1),
            started
        ));
        assert!(world_changed_during_session(started, started));
        assert!(world_changed_during_session(
            started + TimeDelta::seconds(1),
            started
        ));
    }

    #[test]
    fn backup_interval_is_measured_from_last_success() {
        let cutoff = Utc::now() - TimeDelta::minutes(60);
        assert!(backup_is_due(None, cutoff));
        assert!(backup_is_due(Some(cutoff), cutoff));
        assert!(!backup_is_due(Some(cutoff + TimeDelta::seconds(1)), cutoff));
    }

    #[test]
    fn every_snapshot_gets_a_new_archive_name() {
        let temp = tempfile::tempdir().expect("temp dir");
        let base = "2026-09-20_20-00-00-000_My World";
        let first = find_available_name(temp.path(), base, ".zip");
        std::fs::write(temp.path().join(&first), b"first")
            .expect("first backup");
        let second = find_available_name(temp.path(), base, ".zip");

        assert_ne!(first, second);
        assert_eq!(second, "2026-09-20_20-00-00-000_My World (1).zip");
    }

    #[test]
    fn automatic_writer_observes_cancellation_before_archiving() {
        let temp = tempfile::tempdir().expect("temp dir");
        let world = temp.path().join("World");
        std::fs::create_dir_all(&world).expect("world dir");
        std::fs::write(world.join("level.dat"), b"level").expect("level.dat");
        let part = temp.path().join("backup.part");
        let cancelled = AtomicBool::new(true);
        let result = write_backup_archive_sync(
            &world,
            &part,
            "profile",
            "World",
            WorldBackupReason::Scheduled,
            Some(&cancelled),
        );
        assert!(result.is_err());
    }

    #[test]
    fn restore_rejects_zip_path_traversal_without_touching_the_world() {
        let temp = tempfile::tempdir().expect("temp dir");
        let saves = temp.path().join("saves");
        let world = saves.join("World");
        std::fs::create_dir_all(&world).expect("world dir");
        std::fs::write(world.join("level.dat"), b"current").expect("level.dat");

        let backup_path = temp.path().join("unsafe.zip");
        let file = std::fs::File::create(&backup_path).expect("backup file");
        let mut writer = zip::ZipWriter::new(file);
        writer
            .start_file(
                "World/../../escaped.txt",
                zip::write::SimpleFileOptions::default(),
            )
            .expect("zip entry");
        writer.write_all(b"unsafe").expect("zip content");
        writer.finish().expect("finish zip");

        assert!(
            restore_backup_sync(
                &backup_path,
                &saves,
                "World",
                super::lock_world_file_sync(&world).unwrap()
            )
            .is_err()
        );
        assert!(!temp.path().join("escaped.txt").exists());
        let mut current = String::new();
        std::fs::File::open(world.join("level.dat"))
            .expect("current world remains")
            .read_to_string(&mut current)
            .expect("read current world");
        assert_eq!(current, "current");
    }

    #[test]
    fn restore_atomically_replaces_a_valid_world() {
        let temp = tempfile::tempdir().expect("temp dir");
        let saves = temp.path().join("saves");
        let world = saves.join("World");
        std::fs::create_dir_all(&world).expect("world dir");
        std::fs::write(world.join("level.dat"), b"current").expect("level.dat");

        let backup_path = temp.path().join("valid.zip");
        let file = std::fs::File::create(&backup_path).expect("backup file");
        let mut writer = zip::ZipWriter::new(file);
        writer
            .start_file(
                "World/level.dat",
                zip::write::SimpleFileOptions::default(),
            )
            .expect("level entry");
        writer.write_all(b"restored").expect("level content");
        writer
            .start_file(
                "World/region/r.0.0.mca",
                zip::write::SimpleFileOptions::default(),
            )
            .expect("region entry");
        writer.write_all(b"region").expect("region content");
        writer.finish().expect("finish zip");

        restore_backup_sync(
            &backup_path,
            &saves,
            "World",
            super::lock_world_file_sync(&world).unwrap(),
        )
        .expect("restore succeeds");
        assert_eq!(
            std::fs::read(world.join("level.dat")).expect("restored level"),
            b"restored"
        );
        assert_eq!(
            std::fs::read(world.join("region/r.0.0.mca"))
                .expect("restored region"),
            b"region"
        );
    }
}
