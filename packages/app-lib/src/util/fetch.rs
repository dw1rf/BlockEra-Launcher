//! Functions for fetching information from the Internet
use super::io::{self, IOError};
use crate::ErrorKind;
use crate::event::LoadingBarId;
#[cfg(target_os = "windows")]
use crate::event::emit::emit_loading;
use crate::event::emit::emit_loading_with_uuid;
use bytes::Bytes;
use chrono::{DateTime, TimeDelta, Utc};
use parking_lot::Mutex;
use rand::Rng;
use reqwest::Method;
use serde::de::DeserializeOwned;
use std::collections::VecDeque;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::time::{self};
use tokio::sync::Semaphore;
use tokio::{fs::File, io::AsyncWriteExt};

#[derive(Debug)]
pub struct IoSemaphore(pub Semaphore);
#[derive(Debug)]
pub struct FetchSemaphore(pub Arc<Semaphore>);

struct FetchFence {
    inner: Mutex<FenceInner>,
}

impl FetchFence {
    pub fn is_blocked(&self) -> bool {
        self.inner.lock().is_blocked()
    }

    pub fn record_ok(&self) {
        self.inner.lock().record_ok()
    }

    pub fn record_fail(&self) {
        self.inner.lock().record_fail()
    }
}

struct FenceInner {
    failures: VecDeque<DateTime<Utc>>,
    block_until: Option<DateTime<Utc>>,
    block_factor: i32,
}

impl FenceInner {
    const FAILURE_WINDOW: TimeDelta = TimeDelta::minutes(3);
    const FAILURE_THRESHOLD: usize = 4;
    const BLOCK_DURATION_MIN_BASE: TimeDelta = TimeDelta::minutes(2);
    const BLOCK_DURATION_MAX_BASE: TimeDelta = TimeDelta::minutes(5);
    const BLOCK_DURATION_MAX_FACTOR: i32 = 3;

    pub fn new() -> Self {
        Self {
            failures: VecDeque::new(),
            block_until: None,
            block_factor: 0,
        }
    }

    pub fn is_blocked(&mut self) -> bool {
        if let Some(until) = self.block_until {
            if until > Utc::now() {
                return true;
            } else {
                self.block_until = None;
            }
        }

        false
    }

    pub fn record_ok(&mut self) {
        self.prune(Utc::now());
    }

    pub fn record_fail(&mut self) {
        self.prune(Utc::now());
        self.failures.push_back(Utc::now());

        if self.failures.len() >= Self::FAILURE_THRESHOLD {
            self.trigger_block();
        }
    }

    /// Blocks further requests for a random duration between the min and max base durations, scaled by a factor
    /// of how many blocks have been triggered in this session.
    ///
    /// As such, for the first block, the duration will be between 2 and 5 minutes.
    /// - For the second block, between 4 and 10 minutes.
    /// - For the third block and any further blocks, between 6 and 15 minutes.
    fn trigger_block(&mut self) {
        self.block_factor =
            i32::min(self.block_factor + 1, Self::BLOCK_DURATION_MAX_FACTOR);

        let min = Self::BLOCK_DURATION_MIN_BASE
            .checked_mul(self.block_factor)
            .unwrap_or(Self::BLOCK_DURATION_MIN_BASE);
        let max = Self::BLOCK_DURATION_MAX_BASE
            .checked_mul(self.block_factor)
            .unwrap_or(Self::BLOCK_DURATION_MAX_BASE);

        let delta_seconds = (max - min).as_seconds_f64()
            * rand::thread_rng().gen_range(0.0..=1.0);
        let duration =
            min + TimeDelta::milliseconds((delta_seconds * 1000.0) as i64);

        self.block_until = Some(Utc::now() + duration);
    }

    /// Removes all failure points older than the failure window
    fn prune(&mut self, now: DateTime<Utc>) {
        let cutoff = now - Self::FAILURE_WINDOW;

        while let Some(&front) = self.failures.front() {
            if front < cutoff {
                self.failures.pop_front();
            } else {
                break;
            }
        }
    }
}

static GLOBAL_FETCH_FENCE: LazyLock<FetchFence> =
    LazyLock::new(|| FetchFence {
        inner: Mutex::new(FenceInner::new()),
    });

fn reqwest_client_builder() -> reqwest::ClientBuilder {
    let mut headers = reqwest::header::HeaderMap::new();

    let header =
        reqwest::header::HeaderValue::from_str(&crate::launcher_user_agent())
            .unwrap();
    headers.insert(reqwest::header::USER_AGENT, header);
    let mut builder = reqwest::Client::builder()
        .connect_timeout(time::Duration::from_secs(15))
        .read_timeout(time::Duration::from_secs(30))
        .timeout(time::Duration::from_secs(10 * 60))
        .tcp_keepalive(Some(time::Duration::from_secs(10)))
        .default_headers(headers);

    #[cfg(target_os = "windows")]
    if let Some(proxy) = super::windows_proxy::SystemProxy::load() {
        builder = builder
            .proxy(reqwest::Proxy::custom(move |url| proxy.for_url(url)));
        tracing::info!("Using the Windows system proxy configuration");
    }

    builder
}

#[cfg(test)]
fn parse_windows_proxy_server(value: &str) -> Option<String> {
    parse_windows_proxy_for_scheme(value, "https")
}

#[cfg(any(target_os = "windows", test))]
pub(super) fn parse_windows_proxy_for_scheme(
    value: &str,
    scheme: &str,
) -> Option<String> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let selected = if value.contains('=') {
        let entries = value
            .split(';')
            .filter_map(|entry| {
                let (protocol, address) = entry.split_once('=')?;
                Some((protocol.trim(), address.trim()))
            })
            .collect::<Vec<_>>();
        entries
            .iter()
            .find(|(protocol, _)| protocol.eq_ignore_ascii_case(scheme))
            .or_else(|| {
                if scheme == "https" {
                    entries.iter().find(|(protocol, _)| {
                        protocol.eq_ignore_ascii_case("http")
                    })
                } else {
                    None
                }
            })?
            .1
    } else {
        value
    };
    // WinHTTP may return a list of proxies; use its first usable HTTP proxy.
    for address in selected.split([';', ' ']).filter(|part| !part.is_empty()) {
        if address.eq_ignore_ascii_case("DIRECT")
            || address.eq_ignore_ascii_case("PROXY")
        {
            continue;
        }
        let normalized = if address.contains("://") {
            address.to_string()
        } else {
            format!("http://{address}")
        };
        if let Ok(parsed) = reqwest::Url::parse(&normalized)
            && matches!(parsed.scheme(), "http" | "https")
            && parsed.host().is_some()
            && parsed.username().is_empty()
            && parsed.password().is_none()
        {
            return Some(normalized);
        }
    }
    None
}

#[cfg(any(target_os = "windows", test))]
pub(super) fn windows_proxy_bypasses(host: &str, rules: &str) -> bool {
    let host = host.to_ascii_lowercase();
    rules.split([';', ' ']).any(|rule| {
        let rule = rule.trim().to_ascii_lowercase();
        if rule == "<local>" {
            return !host.contains('.') && !host.contains(':');
        }
        if let Some(suffix) = rule.strip_prefix("*.") {
            return host.ends_with(&format!(".{suffix}"));
        }
        rule == "*" || host == rule
    })
}

pub static REQWEST_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest_client_builder()
        .build()
        .expect("Reqwest Client Building Failed")
});

static DOWNLOAD_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest_client_builder()
        .http1_only()
        .pool_max_idle_per_host(0)
        .no_brotli()
        .no_deflate()
        .no_gzip()
        .build()
        .expect("Download Client Building Failed")
});

const FETCH_ATTEMPTS: usize = 4;
const FETCH_RETRY_BASE_DELAY: time::Duration = time::Duration::from_millis(500);

async fn wait_before_fetch_retry(attempt: usize, url: &str, error: String) {
    let delay_multiplier = 1_u32 << attempt.saturating_sub(1).min(4) as u32;
    let delay = FETCH_RETRY_BASE_DELAY.saturating_mul(delay_multiplier);

    tracing::warn!(
        attempt,
        max_attempts = FETCH_ATTEMPTS + 1,
        delay_ms = delay.as_millis(),
        %url,
        %error,
        "Fetch attempt failed; retrying"
    );
    tokio::time::sleep(delay).await;
}

#[cfg(target_os = "windows")]
fn java_curl_command(
    url: &str,
    path: &std::path::Path,
    best_effort: bool,
) -> tokio::process::Command {
    let mut command = tokio::process::Command::new("curl.exe");
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    command.kill_on_drop(true).args([
        "--fail",
        "--location",
        "--silent",
        "--show-error",
        "--http1.1",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--retry",
        "5",
        "--retry-delay",
        "1",
        "--connect-timeout",
        "15",
        "--speed-limit",
        "1024",
        "--speed-time",
        "30",
        "--max-time",
        "600",
        "--continue-at",
        "-",
    ]);
    if best_effort {
        // Schannel still validates the certificate and rejects known revocations.
        // Only unavailable/missing CRL distribution points are tolerated.
        command.arg("--ssl-revoke-best-effort");
    }
    if let Some(system_proxy) = super::windows_proxy::SystemProxy::load()
        && let Ok(parsed) = reqwest::Url::parse(url)
    {
        match system_proxy.for_url(&parsed) {
            Some(proxy) => {
                command.arg("--proxy").arg(proxy);
            }
            None => {
                command.args(["--noproxy", "*"]);
            }
        }
    }
    command.arg("--output").arg(path).arg(url);
    command
}

#[cfg(any(target_os = "windows", test))]
fn offline_revocation(stderr: &[u8]) -> bool {
    let text = String::from_utf8_lossy(stderr).to_ascii_lowercase();
    text.contains("crypt_e_revocation_offline") || text.contains("0x80092013")
}

#[cfg(any(target_os = "windows", test))]
fn java_curl_error(code: Option<i32>, stderr: &[u8]) -> String {
    // The numeric curl/Schannel codes are stable across Windows languages.
    // Localized system messages may use ANSI/OEM bytes, so don't render the
    // repeated, lossy-decoded process output as the user-facing error.
    let reason = if offline_revocation(stderr) {
        "Windows не смогла проверить отзыв сертификата: сервер проверки недоступен (0x80092013). Проверьте соединение и повторите загрузку."
    } else if code == Some(2)
        && String::from_utf8_lossy(stderr).contains("ssl-revoke-best-effort")
    {
        "Системная версия curl устарела и не поддерживает повторную проверку сертификата. Установите обновления Windows и повторите загрузку."
    } else {
        match code {
            Some(5 | 6) => {
                "Не удалось найти сервер загрузки. Проверьте интернет и настройки DNS или прокси."
            }
            Some(7) => {
                "Не удалось подключиться к серверу загрузки. Проверьте интернет и настройки прокси."
            }
            Some(22) => {
                "Сервер загрузки вернул ошибку HTTP. Повторите загрузку позже."
            }
            Some(23) => {
                "Не удалось записать Java на диск. Проверьте свободное место и доступ к папке временных файлов."
            }
            Some(28) => {
                "Сервер загрузки не ответил вовремя. Проверьте соединение и повторите загрузку."
            }
            Some(35) => {
                "Не удалось установить защищённое соединение с сервером загрузки. Проверьте дату, время и настройки сети."
            }
            Some(60) => {
                "Windows не доверяет сертификату сервера загрузки. Проверьте дату, время и обновления сертификатов Windows."
            }
            _ => {
                "Загрузка прервана. Повторите попытку; подробности доступны в журнале лаунчера."
            }
        }
    };
    let status = code.map_or_else(
        || "процесс завершён".to_owned(),
        |code| format!("curl {code}"),
    );
    format!("Не удалось загрузить Java ({status}). {reason}")
}

#[cfg(target_os = "windows")]
async fn fetch_java_with_curl(
    url: &str,
    semaphore: &FetchSemaphore,
) -> crate::Result<Bytes> {
    let temp_path = tempfile::Builder::new()
        .prefix("blockera-java-")
        .suffix(".zip")
        .tempfile()?
        .into_temp_path();

    // curl is an external process: monitor all enclosing downloads independently
    // so pausing the parent future also stops the subprocess network transfer.
    let controls = crate::download_control::active_controls();
    let download_url = url.to_owned();
    let download_path = temp_path.to_path_buf();
    let semaphore = Arc::clone(&semaphore.0);
    let worker = tokio::spawn(async move {
        use crate::download_control::DownloadState;
        let mut interrupted = false;
        let mut best_effort_revocation = false;
        loop {
            if controls
                .iter()
                .any(|control| *control.borrow() == DownloadState::Cancelled)
            {
                return Err(std::io::Error::other("Загрузка Java отменена"));
            }
            if controls
                .iter()
                .any(|control| *control.borrow() == DownloadState::Paused)
            {
                tokio::time::sleep(std::time::Duration::from_millis(25)).await;
                continue;
            }
            // Do not reserve a slot while this Java download is paused.
            let permit = semaphore
                .clone()
                .acquire_owned()
                .await
                .map_err(std::io::Error::other)?;
            if controls
                .iter()
                .any(|control| *control.borrow() != DownloadState::Running)
            {
                continue;
            }
            let mut command = java_curl_command(
                &download_url,
                &download_path,
                best_effort_revocation,
            );
            let mut output = Box::pin(command.output());
            let finished = loop {
                tokio::select! {
                    result = &mut output => break Some(result?),
                    _ = tokio::time::sleep(std::time::Duration::from_millis(25)) => {
                        if controls.iter().any(|control| *control.borrow() != DownloadState::Running) {
                            break None;
                        }
                    }
                }
            };
            // kill_on_drop terminates curl before resuming it with the existing partial file.
            drop(output);
            drop(permit);
            if let Some(output) = finished {
                if !output.status.success()
                    && !best_effort_revocation
                    && offline_revocation(&output.stderr)
                {
                    // Retry this specific offline-CRL condition once, never a
                    // revoked/untrusted certificate or an arbitrary TLS error.
                    best_effort_revocation = true;
                    continue;
                }
                if interrupted && !output.status.success() {
                    // Some mirrors do not implement HTTP Range; retry the current file from zero.
                    tokio::fs::write(&download_path, []).await?;
                    interrupted = false;
                    continue;
                }
                return Ok(output);
            }
            interrupted = true;
        }
    });
    struct AbortWorker(tokio::task::AbortHandle);
    impl Drop for AbortWorker {
        fn drop(&mut self) {
            self.0.abort();
        }
    }
    let _abort = AbortWorker(worker.abort_handle());
    let output = worker.await.map_err(std::io::Error::other)??;

    if !output.status.success() {
        tracing::debug!(status = ?output.status.code(), stderr = %String::from_utf8_lossy(&output.stderr), "Java download process failed");
        return Err(std::io::Error::other(java_curl_error(
            output.status.code(),
            &output.stderr,
        ))
        .into());
    }

    let bytes = tokio::fs::read(&*temp_path).await?;
    tracing::info!(
        url,
        size = bytes.len(),
        "Downloaded Java runtime with curl"
    );
    Ok(Bytes::from(bytes))
}

#[tracing::instrument(skip(semaphore))]
pub async fn fetch(
    url: &str,
    sha1: Option<&str>,
    semaphore: &FetchSemaphore,
    _exec: impl sqlx::Executor<'_, Database = sqlx::Sqlite>,
) -> crate::Result<Bytes> {
    // Raw file downloads (including manifests, icons, mirrors and Java) are anonymous.
    fetch_advanced_once(
        Method::GET,
        url,
        sha1,
        None,
        None,
        None,
        semaphore,
        None,
    )
    .await
    .map_err(|error| map_modrinth_error(url, error))
}

#[tracing::instrument(skip(json_body, semaphore))]
pub async fn fetch_json<T>(
    method: Method,
    url: &str,
    sha1: Option<&str>,
    json_body: Option<serde_json::Value>,
    semaphore: &FetchSemaphore,
    exec: impl sqlx::Executor<'_, Database = sqlx::Sqlite>,
) -> crate::Result<T>
where
    T: DeserializeOwned,
{
    let result = fetch_advanced(
        method, url, sha1, json_body, None, None, semaphore, exec,
    )
    .await?;
    let value = serde_json::from_slice(&result)?;
    Ok(value)
}

// Saved sessions may be used only for configured, exact HTTPS API origins and paths.
fn trusted_api_url(url: &str, bases: &[&str]) -> bool {
    let Ok(url) = reqwest::Url::parse(url) else {
        return false;
    };
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port_or_known_default() != Some(443)
    {
        return false;
    }

    bases
        .iter()
        .filter_map(|base| reqwest::Url::parse(base).ok())
        .any(|base| {
            base.scheme() == "https"
                && base.origin() == url.origin()
                && base.path().ends_with('/')
                && url.path().starts_with(base.path())
        })
}

fn is_api_url(url: &str) -> bool {
    trusted_api_url(
        url,
        &[env!("MODRINTH_API_URL"), env!("MODRINTH_API_URL_V3")],
    )
}

fn is_modrinth_url(url: &str) -> bool {
    is_api_url(url)
        || reqwest::Url::parse(url).is_ok_and(|url| {
            url.scheme() == "https"
                && url.port_or_known_default() == Some(443)
                && url.username().is_empty()
                && url.password().is_none()
                && matches!(
                    url.host_str(),
                    Some("api.modrinth.com" | "cdn.modrinth.com")
                )
        })
}

// Authenticated API requests may redirect only within that same trusted origin.
static AUTHENTICATED_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest_client_builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 10
                || !is_api_url(attempt.url().as_str())
                || attempt.previous().last().is_none_or(|previous| {
                    previous.origin() != attempt.url().origin()
                })
            {
                attempt.error("Refused authenticated request redirect")
            } else {
                attempt.follow()
            }
        }))
        .build()
        .expect("Authenticated Client Building Failed")
});

fn map_modrinth_error(url: &str, error: crate::Error) -> crate::Error {
    if !is_modrinth_url(url) {
        return error;
    }

    let user_error = match error.raw.as_ref() {
        ErrorKind::ApiIsDownError => {
            Some(ErrorKind::ModrinthServiceUnavailable)
        }
        ErrorKind::FetchError(fetch_error)
            if fetch_error
                .status()
                .is_some_and(|status| status.is_server_error()) =>
        {
            Some(ErrorKind::ModrinthServiceUnavailable)
        }
        ErrorKind::FetchError(fetch_error)
            if fetch_error.is_connect()
                || fetch_error.is_timeout()
                || (!fetch_error.is_builder()
                    && fetch_error.status().is_none()) =>
        {
            Some(ErrorKind::ModrinthConnectionError)
        }
        _ => None,
    };

    if let Some(user_error) = user_error {
        tracing::warn!(url, technical_error = %error, "Modrinth request failed");
        user_error.into()
    } else {
        error
    }
}

/// Downloads a file with retry and checksum functionality
#[tracing::instrument(skip(json_body, semaphore, header))]
#[allow(clippy::too_many_arguments)]
pub async fn fetch_advanced(
    method: Method,
    url: &str,
    sha1: Option<&str>,
    json_body: Option<serde_json::Value>,
    header: Option<(&str, &str)>,
    loading_bar: Option<(&LoadingBarId, f64)>,
    semaphore: &FetchSemaphore,
    exec: impl sqlx::Executor<'_, Database = sqlx::Sqlite>,
) -> crate::Result<Bytes> {
    let explicit_auth = header
        .as_ref()
        .is_some_and(|(name, _)| name.eq_ignore_ascii_case("authorization"));
    let trusted_api = is_api_url(url);
    if explicit_auth && (!trusted_api || loading_bar.is_some()) {
        return Err(ErrorKind::InputError(
            "Refused authentication for a non-API request".into(),
        )
        .into());
    }
    let credentials = if !explicit_auth && trusted_api && loading_bar.is_none()
    {
        crate::state::ModrinthCredentials::get_active(exec).await?
    } else {
        None
    };
    fetch_advanced_once(
        method,
        url,
        sha1,
        json_body,
        header,
        loading_bar,
        semaphore,
        credentials,
    )
    .await
    .map_err(|error| map_modrinth_error(url, error))
}

#[allow(clippy::too_many_arguments)]
async fn fetch_advanced_once(
    method: Method,
    url: &str,
    sha1: Option<&str>,
    json_body: Option<serde_json::Value>,
    header: Option<(&str, &str)>,
    loading_bar: Option<(&LoadingBarId, f64)>,
    semaphore: &FetchSemaphore,
    credentials: Option<crate::state::ModrinthCredentials>,
) -> crate::Result<Bytes> {
    #[cfg(target_os = "windows")]
    if method == Method::GET
        && (url.starts_with("https://cdn.azul.com/")
            || url.starts_with("https://api.adoptium.net/v3/binary/"))
    {
        let bytes = fetch_java_with_curl(url, semaphore).await?;

        if let Some(sha1) = sha1 {
            let hash = sha1_async(bytes.clone()).await?;
            if hash != sha1 {
                return Err(ErrorKind::HashError(sha1.to_string(), hash).into());
            }
        }

        if let Some((bar, total)) = loading_bar {
            emit_loading(bar, total, None)?;
        }

        return Ok(bytes);
    }

    let mut controls = crate::download_control::active_controls();
    let controlled_download = method == Method::GET && !controls.is_empty();
    // The parent operation deliberately stops being polled when paused. A separate
    // worker must notice the pause, drop its HTTP response and release its permit.
    let url = url.to_owned();
    let sha1 = sha1.map(str::to_owned);
    let header =
        header.map(|(name, value)| (name.to_owned(), value.to_owned()));
    let bar = loading_bar.map(|(bar, total)| (bar.uuid(), total));
    let semaphore = Arc::clone(&semaphore.0);
    let worker = async move {
        let is_api = is_api_url(&url);
        let authenticated = credentials.is_some()
            || header.as_ref().is_some_and(|(name, _)| {
                name.eq_ignore_ascii_case("authorization")
            });
        let client = if authenticated {
            if !is_api {
                return Err(ErrorKind::InputError(
                    "Refused authentication for a non-API request".into(),
                )
                .into());
            }
            &*AUTHENTICATED_CLIENT
        } else if bar.is_some()
            || method == Method::GET && sha1.is_some() && !is_api
        {
            // Checksum-verified file fetches (assets, mods, libraries) also
            // need the non-pooled HTTP/1 client; avoid stale pooled CDN streams.
            &*DOWNLOAD_CLIENT
        } else {
            &*REQWEST_CLIENT
        };
        let mut attempt = 1;
        loop {
            let operation = || async {
                // Release the slot on success, failure, pause or cancellation.
                // Retrying requests rejoin the queue rather than blocking it.
                let _permit = semaphore.acquire().await?;
                if is_api && GLOBAL_FETCH_FENCE.is_blocked() {
                    return Err(ErrorKind::ApiIsDownError.into());
                }
                let mut req = client.request(method.clone(), &url);
                if let Some(ref body) = json_body {
                    req = req.json(body);
                }
                if let Some((ref name, ref value)) = header {
                    req = req.header(name.as_str(), value.as_str());
                }
                if let Some(ref creds) = credentials {
                    req = req.header("Authorization", &creds.session);
                }
                Ok(fetch_request_attempt(req, sha1.as_deref(), bar, is_api)
                    .await)
            };
            let result = if controlled_download {
                crate::download_control::run_interruptible(
                    &mut controls,
                    operation,
                )
                .await?
            } else {
                operation().await?
            };
            let error = match result {
                AttemptResult::Success(bytes) => {
                    tracing::trace!("Done downloading URL {url}");
                    if is_api {
                        GLOBAL_FETCH_FENCE.record_ok();
                    }
                    return Ok(bytes);
                }
                AttemptResult::Fatal(error) => return Err(error),
                AttemptResult::Retry(error) => error,
            };
            if attempt > FETCH_ATTEMPTS {
                return Err(error);
            }
            wait_before_fetch_retry(attempt, &url, format!("{error:?}")).await;
            attempt += 1;
        }
    };
    if controlled_download {
        let worker = tokio::spawn(worker);
        struct AbortWorker(tokio::task::AbortHandle);
        impl Drop for AbortWorker {
            fn drop(&mut self) {
                self.0.abort();
            }
        }
        let _abort = AbortWorker(worker.abort_handle());
        worker.await?
    } else {
        worker.await
    }
}

enum AttemptResult {
    Success(Bytes),
    Retry(crate::Error),
    Fatal(crate::Error),
}

// Keep live progress, but retract only this attempt's contribution on any error
// or cancellation. Actual transferred bytes remain a network-traffic counter.
struct AttemptProgress {
    bar: Option<(uuid::Uuid, f64)>,
    credited: f64,
    committed: bool,
}

impl AttemptProgress {
    fn new(bar: Option<(uuid::Uuid, f64)>) -> Self {
        Self {
            bar,
            credited: 0.0,
            committed: false,
        }
    }

    fn chunk(
        &mut self,
        bytes: usize,
        length: Option<u64>,
    ) -> crate::Result<()> {
        if let Some((bar, total)) = self.bar {
            let fraction = length
                .filter(|length| *length > 0)
                .map_or(0.0, |length| (bytes as f64 / length as f64) * total)
                .min((total - self.credited).max(0.0));
            // Record the increment even if the frontend event emission fails.
            self.credited += fraction;
            emit_loading_with_uuid(bar, fraction, bytes as u64, None)?;
        }
        Ok(())
    }

    fn finish(mut self) -> crate::Result<()> {
        if let Some((bar, total)) = self.bar {
            let remaining = (total - self.credited).max(0.0);
            self.credited += remaining;
            emit_loading_with_uuid(bar, remaining, 0, None)?;
        }
        self.committed = true;
        Ok(())
    }
}

impl Drop for AttemptProgress {
    fn drop(&mut self) {
        if !self.committed && self.credited > 0.0 {
            if let Some((bar, _)) = self.bar {
                let _ = emit_loading_with_uuid(bar, -self.credited, 0, None);
            }
        }
    }
}

async fn fetch_request_attempt(
    request: reqwest::RequestBuilder,
    sha1: Option<&str>,
    bar: Option<(uuid::Uuid, f64)>,
    is_api: bool,
) -> AttemptResult {
    let resp = match request.send().await {
        Ok(resp) => resp,
        Err(error) => return AttemptResult::Retry(error.into()),
    };
    if resp.status().is_server_error() {
        if is_api {
            GLOBAL_FETCH_FENCE.record_fail();
        }
        return AttemptResult::Retry(
            resp.error_for_status_ref().unwrap_err().into(),
        );
    }
    if resp.status().is_client_error() {
        let backup_error = resp.error_for_status_ref().unwrap_err();
        if let Ok(error) = resp.json().await {
            return AttemptResult::Fatal(
                ErrorKind::LabrinthError(error).into(),
            );
        }
        return AttemptResult::Fatal(backup_error.into());
    }
    let mut progress = AttemptProgress::new(bar);
    let bytes = if bar.is_some() {
        use futures::StreamExt;
        let length = resp.content_length();
        let mut stream = resp.bytes_stream();
        let mut bytes = Vec::new();
        while let Some(item) = stream.next().await {
            let chunk = match item {
                Ok(chunk) => chunk,
                Err(error) => return AttemptResult::Retry(error.into()),
            };
            bytes.extend_from_slice(&chunk);
            if let Err(error) = progress.chunk(chunk.len(), length) {
                return AttemptResult::Fatal(error);
            }
        }
        Bytes::from(bytes)
    } else {
        match resp.bytes().await {
            Ok(bytes) => bytes,
            Err(error) => return AttemptResult::Retry(error.into()),
        }
    };
    if let Some(sha1) = sha1 {
        let hash = match sha1_async(bytes.clone()).await {
            Ok(hash) => hash,
            Err(error) => return AttemptResult::Fatal(error),
        };
        if hash != sha1 {
            return AttemptResult::Retry(
                ErrorKind::HashError(sha1.to_string(), hash).into(),
            );
        }
    }
    if let Err(error) = progress.finish() {
        return AttemptResult::Fatal(error);
    }
    AttemptResult::Success(bytes)
}

/// Downloads a file from specified mirrors
#[tracing::instrument(skip(semaphore))]
pub async fn fetch_mirrors(
    mirrors: &[&str],
    sha1: Option<&str>,
    semaphore: &FetchSemaphore,
    exec: impl sqlx::Executor<'_, Database = sqlx::Sqlite> + Copy,
) -> crate::Result<Bytes> {
    if mirrors.is_empty() {
        return Err(
            ErrorKind::InputError("No mirrors provided!".to_string()).into()
        );
    }

    for (index, mirror) in mirrors.iter().enumerate() {
        let result = fetch(mirror, sha1, semaphore, exec).await;

        if result.is_ok() || (result.is_err() && index == (mirrors.len() - 1)) {
            return result;
        }
    }

    unreachable!()
}

pub async fn read_json<T>(
    path: &Path,
    semaphore: &IoSemaphore,
) -> crate::Result<T>
where
    T: DeserializeOwned,
{
    let _permit = semaphore.0.acquire().await?;

    let json = io::read(path).await?;
    let json = serde_json::from_slice::<T>(&json)?;

    Ok(json)
}

#[tracing::instrument(skip(bytes, semaphore))]
pub async fn write(
    path: &Path,
    bytes: &[u8],
    semaphore: &IoSemaphore,
) -> crate::Result<()> {
    let _permit = semaphore.0.acquire().await?;

    if let Some(parent) = path.parent() {
        io::create_dir_all(parent).await?;
    }

    let mut file = File::create(path)
        .await
        .map_err(|e| IOError::with_path(e, path))?;
    file.write_all(bytes)
        .await
        .map_err(|e| IOError::with_path(e, path))?;
    tracing::trace!("Done writing file {}", path.display());
    Ok(())
}

pub async fn copy(
    src: impl AsRef<Path>,
    dest: impl AsRef<Path>,
    semaphore: &IoSemaphore,
) -> crate::Result<()> {
    let src: &Path = src.as_ref();
    let dest = dest.as_ref();

    let _permit = semaphore.0.acquire().await?;

    if let Some(parent) = dest.parent() {
        io::create_dir_all(parent).await?;
    }

    io::copy(src, dest).await?;
    tracing::trace!(
        "Done copying file {} to {}",
        src.display(),
        dest.display()
    );
    Ok(())
}

// Writes a icon to the cache and returns the absolute path of the icon within the cache directory
#[tracing::instrument(skip(bytes, semaphore))]
pub async fn write_cached_icon(
    icon_path: &str,
    cache_dir: &Path,
    bytes: Bytes,
    semaphore: &IoSemaphore,
) -> crate::Result<PathBuf> {
    let extension = Path::new(&icon_path).extension().and_then(OsStr::to_str);
    let hash = sha1_async(bytes.clone()).await?;
    let path = cache_dir.join("icons").join(if let Some(ext) = extension {
        format!("{hash}.{ext}")
    } else {
        hash
    });

    write(&path, &bytes, semaphore).await?;

    let path = io::canonicalize(path)?;
    Ok(path)
}

pub async fn sha1_async(bytes: Bytes) -> crate::Result<String> {
    let hash = tokio::task::spawn_blocking(move || {
        sha1_smol::Sha1::from(bytes).hexdigest()
    })
    .await?;

    Ok(hash)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeDelta, Utc};
    use tokio::io::AsyncReadExt as _;

    #[tokio::test]
    async fn pause_releases_stalled_http_slot_and_resume_retries_file() {
        use crate::download_control::{self, DownloadState};
        use tokio::sync::oneshot;
        let listener =
            tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        let (started_tx, started_rx) = oneshot::channel();
        let server = tokio::spawn(async move {
            let (mut stalled, _) = listener.accept().await.unwrap();
            let mut request = [0; 1024];
            stalled.read(&mut request).await.unwrap();
            stalled
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\na")
                .await
                .unwrap();
            started_tx.send(()).unwrap();
            let (mut resumed, _) = listener.accept().await.unwrap();
            resumed.read(&mut request).await.unwrap();
            resumed.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\ndone").await.unwrap();
            resumed.shutdown().await.unwrap();
            drop(stalled);
        });
        let id = uuid::Uuid::new_v4();
        let semaphore = Arc::new(Semaphore::new(1));
        let worker_semaphore = Arc::clone(&semaphore);
        let worker = tokio::spawn(download_control::run(id, async move {
            fetch_advanced_once(
                Method::GET,
                &url,
                None,
                None,
                None,
                None,
                &FetchSemaphore(worker_semaphore),
                None,
            )
            .await
        }));
        tokio::time::timeout(time::Duration::from_secs(5), started_rx)
            .await
            .unwrap()
            .unwrap();
        download_control::set(id, DownloadState::Paused).unwrap();
        let slot = tokio::time::timeout(
            time::Duration::from_secs(3),
            semaphore.acquire(),
        )
        .await
        .expect("paused request releases its permit")
        .unwrap();
        drop(slot);
        download_control::set(id, DownloadState::Running).unwrap();
        let bytes = tokio::time::timeout(time::Duration::from_secs(5), worker)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(&bytes[..], b"done");
        server.await.unwrap();
        assert_eq!(semaphore.available_permits(), 1);
    }

    #[cfg(not(feature = "tauri"))]
    #[tokio::test]
    async fn stalled_body_timeout_and_successful_retry_keep_progress_accurate()
    {
        use crate::event::{LoadingBarType, emit::init_loading};
        let event_state = crate::EventState::init().await.unwrap();
        let bar =
            init_loading(LoadingBarType::LegacyDataMigration, 100.0, "test")
                .await
                .unwrap();
        let listener =
            tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut stalled, _) = listener.accept().await.unwrap();
            let mut request = [0; 1024];
            stalled.read(&mut request).await.unwrap();
            stalled
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\na")
                .await
                .unwrap();
            let (mut resumed, _) = listener.accept().await.unwrap();
            resumed.read(&mut request).await.unwrap();
            resumed.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\ndone").await.unwrap();
            resumed.shutdown().await.unwrap();
            drop(stalled);
        });
        let client = reqwest::Client::builder()
            .no_proxy()
            .http1_only()
            .pool_max_idle_per_host(0)
            .read_timeout(time::Duration::from_millis(250))
            .timeout(time::Duration::from_secs(3))
            .build()
            .unwrap();
        let bar_info = Some((bar.uuid(), 100.0));
        assert!(matches!(
            fetch_request_attempt(client.get(&url), None, bar_info, false)
                .await,
            AttemptResult::Retry(_)
        ));
        let after_failure =
            event_state.loading_bars.get(&bar.uuid()).unwrap().clone();
        assert_eq!(after_failure.current, 0.0);
        assert_eq!(after_failure.downloaded_bytes, 1);
        assert!(matches!(
            fetch_request_attempt(client.get(&url), None, bar_info, false)
                .await,
            AttemptResult::Success(_)
        ));
        assert_eq!(
            event_state.loading_bars.get(&bar.uuid()).unwrap().current,
            100.0
        );
        server.await.unwrap();
    }

    #[test]
    fn java_download_offline_revocation_is_one_readable_error() {
        let mut stderr =
            b"curl: (35) schannel: CRYPT_E_REVOCATION_OFFLINE (0x80092013) - "
                .to_vec();
        stderr.extend_from_slice(&[0xcf, 0xf0, 0xee, 0xe2]);
        let stderr = stderr.repeat(6);
        let message = java_curl_error(Some(35), &stderr);
        assert!(offline_revocation(&stderr));
        assert_eq!(message.matches("0x80092013").count(), 1);
        assert_eq!(message.matches("Не удалось загрузить Java").count(), 1);
        assert!(!message.contains('\u{fffd}'));
        assert!(message.chars().count() < 300);
    }

    #[test]
    fn java_download_never_treats_revoked_or_untrusted_certificates_as_offline()
    {
        for stderr in [
            &b"curl: (60) CERT_E_REVOKED (0x800B010C)"[..],
            &b"curl: (60) SEC_E_UNTRUSTED_ROOT (0x80090325)"[..],
            &b"curl: (35) SSL handshake failed"[..],
        ] {
            assert!(!offline_revocation(stderr));
        }
        assert!(
            java_curl_error(Some(60), b"certificate failed")
                .contains("не доверяет сертификату")
        );
        assert!(
            java_curl_error(
                Some(2),
                b"unknown option --ssl-revoke-best-effort"
            )
            .contains("устарела")
        );
        assert!(
            java_curl_error(Some(28), b"timeout")
                .contains("не ответил вовремя")
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn java_download_curl_keeps_tls_validation_and_limits_revocation_fallback()
    {
        let path = std::path::Path::new(r"C:\Temp\runtime.zip");
        let strict =
            java_curl_command("https://cdn.azul.com/runtime.zip", path, false);
        let fallback =
            java_curl_command("https://cdn.azul.com/runtime.zip", path, true);
        let args = |command: &tokio::process::Command| {
            command
                .as_std()
                .get_args()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        };
        let strict = args(&strict);
        let fallback = args(&fallback);
        assert!(!strict.iter().any(|arg| arg == "--ssl-revoke-best-effort"));
        assert!(fallback.iter().any(|arg| arg == "--ssl-revoke-best-effort"));
        for args in [strict, fallback] {
            assert!(!args.iter().any(|arg| matches!(
                arg.as_str(),
                "--insecure" | "-k" | "--ssl-no-revoke" | "--retry-all-errors"
            )));
            assert!(
                args.windows(2)
                    .any(|pair| pair == ["--proto-redir", "=https"])
            );
        }
    }

    #[test]
    fn parses_windows_proxy_server_formats() {
        assert_eq!(
            parse_windows_proxy_server("http://127.0.0.1:10809"),
            Some("http://127.0.0.1:10809".to_string())
        );
        assert_eq!(
            parse_windows_proxy_server("127.0.0.1:10809"),
            Some("http://127.0.0.1:10809".to_string())
        );
        assert_eq!(
            parse_windows_proxy_server(
                "http=127.0.0.1:8080;https=127.0.0.1:10809"
            ),
            Some("http://127.0.0.1:10809".to_string())
        );
    }

    #[test]
    fn windows_proxy_respects_protocol_and_bypass() {
        let config = "http=127.0.0.1:8080;https=127.0.0.1:10809";
        assert_eq!(
            parse_windows_proxy_for_scheme(config, "http").as_deref(),
            Some("http://127.0.0.1:8080")
        );
        assert_eq!(
            parse_windows_proxy_for_scheme(config, "https").as_deref(),
            Some("http://127.0.0.1:10809")
        );
        assert!(windows_proxy_bypasses("intranet", "<local>;*.example.org"));
        assert!(windows_proxy_bypasses(
            "download.example.org",
            "*.example.org"
        ));
        assert!(!windows_proxy_bypasses(
            "download.example.org.evil",
            "*.example.org"
        ));
    }

    #[test]
    fn rejects_unusable_windows_proxy_values() {
        assert_eq!(parse_windows_proxy_server(""), None);
        assert_eq!(parse_windows_proxy_server("socks=127.0.0.1:1080"), None);
        assert_eq!(parse_windows_proxy_server("file:///proxy"), None);
    }

    #[tokio::test]
    async fn modrinth_connection_errors_are_user_friendly() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind test listener");
        let address = listener.local_addr().expect("test listener address");
        drop(listener);

        let error = REQWEST_CLIENT
            .get(format!("http://{address}/file"))
            .send()
            .await
            .expect_err("closed local port should reject the request");
        let mapped = map_modrinth_error(
            "https://cdn.modrinth.com/data/project/file.jar",
            error.into(),
        );

        assert!(matches!(
            mapped.raw.as_ref(),
            ErrorKind::ModrinthConnectionError
        ));
    }

    #[tokio::test]
    async fn modrinth_server_errors_are_distinct_from_rate_limits() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind test listener");
        let address = listener.local_addr().expect("test listener address");
        let server = tokio::spawn(async move {
            let (mut stream, _) =
                listener.accept().await.expect("accept request");
            let mut request = [0_u8; 1024];
            let _ = stream.read(&mut request).await.expect("read request");
            stream
                .write_all(
                    b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .await
                .expect("write response");
            stream.shutdown().await.expect("close response");
        });

        let error = REQWEST_CLIENT
            .get(format!("http://{address}/api"))
            .send()
            .await
            .expect("receive response")
            .error_for_status()
            .expect_err("503 should be an error");
        server.await.expect("test server task");
        let mapped = map_modrinth_error(
            "https://api.modrinth.com/v2/search",
            error.into(),
        );

        assert!(matches!(
            mapped.raw.as_ref(),
            ErrorKind::ModrinthServiceUnavailable
        ));

        let rate_limit: crate::Error =
            ErrorKind::LabrinthError(crate::error::LabrinthError {
                error: "rate_limit".to_string(),
                description: "Too many requests".to_string(),
            })
            .into();
        let mapped = map_modrinth_error(
            "https://api.modrinth.com/v2/search",
            rate_limit,
        );
        assert!(matches!(mapped.raw.as_ref(), ErrorKind::LabrinthError(_)));
    }

    #[test]
    fn test_fence_block_after_4_fails() {
        // Update tests if the FenceInner constants change

        let mut fence = FenceInner::new();

        fence.record_fail();
        assert!(!fence.is_blocked());

        fence.record_fail();
        assert!(!fence.is_blocked());

        fence.record_fail();
        assert!(!fence.is_blocked());

        fence.record_fail();
        assert!(fence.is_blocked());
    }

    #[test]
    fn test_fence_block_after_4_fails_with_oks() {
        // Update tests if the FenceInner constants change

        let mut fence = FenceInner::new();

        fence.record_fail();
        assert!(!fence.is_blocked());

        fence.record_fail();
        assert!(!fence.is_blocked());

        fence.record_ok();
        assert!(!fence.is_blocked());

        fence.record_fail();
        assert!(!fence.is_blocked());

        fence.record_fail();
        assert!(fence.is_blocked());
    }

    #[test]
    fn test_fence_not_blocked_after_fails_expire() {
        // Update tests if the FenceInner constants change

        let mut fence = FenceInner::new();

        fence.record_fail();
        assert!(!fence.is_blocked());

        fence.record_fail();
        assert!(!fence.is_blocked());

        fence.prune(Utc::now() + TimeDelta::seconds(60 * 3 + 55)); // Should prune all failures

        fence.record_fail();
        assert!(!fence.is_blocked());

        fence.record_fail();
        assert!(!fence.is_blocked());

        fence.record_fail();
        assert!(!fence.is_blocked());

        fence.record_fail();
        assert!(fence.is_blocked());
    }

    #[test]
    fn test_fence_trigger_block_windows() {
        // brute force flukes
        for i in 0..128 {
            let mut fence = FenceInner::new();

            fence.trigger_block();
            assert!(fence.is_blocked(), "Should be blocked (attempt {i})");

            let block_until = fence.block_until.unwrap();
            assert!(
                block_until > Utc::now() + TimeDelta::seconds(60 + 55),
                "Should be more than 2 minutes (with some leeway) (attempt {i})"
            ); // more than 2 minutes (with some leeway)
            assert!(
                block_until < Utc::now() + TimeDelta::seconds(60 * 5),
                "Should be less than 5 minutes (attempt {i})"
            ); // less than 5 minutes

            fence.block_until = None;

            fence.trigger_block();
            let block_until = fence.block_until.unwrap();
            assert!(
                block_until > Utc::now() + TimeDelta::seconds(60 * 3 + 55),
                "Should be more than 4 minutes (with some leeway) (attempt {i})"
            ); // more than 4 minutes (with some leeway)
            assert!(
                block_until < Utc::now() + TimeDelta::seconds(60 * 10),
                "Should be less than 10 minutes (attempt {i})"
            ); // less than 10 minutes

            fence.block_until = None;

            fence.trigger_block();
            let block_until = fence.block_until.unwrap();
            assert!(
                block_until > Utc::now() + TimeDelta::seconds(60 * 5 + 55),
                "Should be more than 6 minutes (with some leeway) (attempt {i})"
            ); // more than 6 minutes (with some leeway)
            assert!(
                block_until < Utc::now() + TimeDelta::seconds(60 * 15),
                "Should be less than 15 minutes (attempt {i})"
            ); // less than 15 minutes
        }
    }
}

#[cfg(test)]
mod credential_destination_tests {
    use super::trusted_api_url;

    #[test]
    fn only_exact_https_api_origins_and_paths_accept_credentials() {
        let bases = [
            "https://api.example.invalid/v2/",
            "https://api.example.invalid/v3/",
        ];
        for url in [
            "https://api.example.invalid/v2/project/test",
            "https://api.example.invalid/v3/friends",
            "https://api.example.invalid:443/v2/user",
        ] {
            assert!(trusted_api_url(url, &bases));
        }
        for url in [
            "https://files.example.invalid/v2/user",
            "https://api.example.invalid.other.invalid/v2/user",
            "https://api.example.invalid@other.invalid/v2/user",
            "https://name:password@api.example.invalid/v2/user",
            "http://api.example.invalid/v2/user",
            "https://api.example.invalid:8443/v2/user",
            "https://api.example.invalid/v20/user",
            "https://api.example.invalid/v2/../other",
        ] {
            assert!(!trusted_api_url(url, &bases));
        }
    }
}
