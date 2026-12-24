//! Functions for fetching information from the Internet
use super::io::{self, IOError};
use crate::ErrorKind;
use crate::event::LoadingBarId;
use crate::event::emit::{emit_loading, emit_loading_with_bytes};
use bytes::Bytes;
use chrono::{DateTime, TimeDelta, Utc};
use parking_lot::Mutex;
use rand::Rng;
use reqwest::Method;
use serde::de::DeserializeOwned;
use std::collections::VecDeque;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{self};
use tokio::sync::Semaphore;
use tokio::{fs::File, io::AsyncWriteExt};

#[derive(Debug)]
pub struct IoSemaphore(pub Semaphore);
#[derive(Debug)]
pub struct FetchSemaphore(pub Semaphore);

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
    if let Some(proxy_url) = windows_system_proxy_url() {
        match reqwest::Proxy::all(&proxy_url) {
            Ok(proxy) => {
                let no_proxy =
                    reqwest::NoProxy::from_string("localhost,127.0.0.1,::1");
                builder = builder.proxy(proxy.no_proxy(no_proxy));
                tracing::info!("Using the Windows system proxy");
            }
            Err(error) => {
                tracing::warn!(
                    %error,
                    "Ignoring an invalid Windows system proxy"
                );
            }
        }
    }

    builder
}

fn parse_windows_proxy_server(value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }

    let selected = if value.contains('=') {
        let entries = value.split(';').filter_map(|entry| {
            let (protocol, address) = entry.split_once('=')?;
            Some((protocol.trim().to_ascii_lowercase(), address.trim()))
        });
        let entries = entries.collect::<Vec<_>>();
        entries
            .iter()
            .find(|(protocol, _)| protocol == "https")
            .or_else(|| entries.iter().find(|(protocol, _)| protocol == "http"))
            .map(|(_, address)| *address)?
    } else {
        value
    };

    let normalized = if selected.contains("://") {
        selected.to_string()
    } else {
        format!("http://{selected}")
    };
    let parsed = reqwest::Url::parse(&normalized).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host().is_none() {
        return None;
    }

    Some(normalized)
}

#[cfg(target_os = "windows")]
fn windows_system_proxy_url() -> Option<String> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    let internet_settings = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings",
        )
        .ok()?;
    let enabled = internet_settings.get_value::<u32, _>("ProxyEnable").ok()?;
    if enabled == 0 {
        return None;
    }

    let server = internet_settings
        .get_value::<String, _>("ProxyServer")
        .ok()?;
    parse_windows_proxy_server(&server)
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
async fn fetch_java_with_curl(url: &str) -> crate::Result<Bytes> {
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
    fetch_advanced_once(Method::GET, url, sha1, None, None, None, semaphore, None)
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
    trusted_api_url(url, &[env!("MODRINTH_API_URL"), env!("MODRINTH_API_URL_V3")])
}

fn is_modrinth_url(url: &str) -> bool {
    is_api_url(url)
        || reqwest::Url::parse(url).is_ok_and(|url| {
            url.scheme() == "https"
                && url.port_or_known_default() == Some(443)
                && url.username().is_empty()
                && url.password().is_none()
                && matches!(url.host_str(), Some("api.modrinth.com" | "cdn.modrinth.com"))
        })
}

// Authenticated API requests may redirect only within that same trusted origin.
static AUTHENTICATED_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest_client_builder()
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
    let explicit_auth = header.as_ref().is_some_and(|(name, _)| {
        name.eq_ignore_ascii_case("authorization")
    });
    let trusted_api = is_api_url(url);
    if explicit_auth && (!trusted_api || loading_bar.is_some()) {
        return Err(ErrorKind::InputError(
            "Refused authentication for a non-API request".into(),
        ).into());
    }
    let credentials = if !explicit_auth && trusted_api && loading_bar.is_none() {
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
    let _permit = semaphore.0.acquire().await?;

    #[cfg(target_os = "windows")]
    if method == Method::GET
        && (url.starts_with("https://cdn.azul.com/")
            || url.starts_with("https://api.adoptium.net/v3/binary/"))
    {
        let bytes = fetch_java_with_curl(url).await?;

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

    let is_api_url = is_api_url(url);

    for attempt in 1..=(FETCH_ATTEMPTS + 1) {
        if is_api_url && GLOBAL_FETCH_FENCE.is_blocked() {
            return Err(ErrorKind::ApiIsDownError.into());
        }

        let authenticated = credentials.is_some()
            || header.as_ref().is_some_and(|(name, _)| name.eq_ignore_ascii_case("authorization"));
        let client = if authenticated {
            &*AUTHENTICATED_CLIENT
        } else if loading_bar.is_some() {
            &*DOWNLOAD_CLIENT
        } else {
            &*REQWEST_CLIENT
        };
        let mut req = client.request(method.clone(), url);

        if let Some(body) = json_body.clone() {
            req = req.json(&body);
        }

        if let Some(header) = header {
            req = req.header(header.0, header.1);
        }

        if let Some(ref creds) = credentials {
            req = req.header("Authorization", &creds.session);
        }

        let result = req.send().await;
        match result {
            Ok(resp) => {
                if resp.status().is_server_error() {
                    if is_api_url {
                        GLOBAL_FETCH_FENCE.record_fail();
                    }

                    if attempt <= FETCH_ATTEMPTS {
                        let error = resp
                            .error_for_status_ref()
                            .expect_err("server error status")
                            .to_string();
                        wait_before_fetch_retry(attempt, url, error).await;
                        continue;
                    }
                }

                if resp.status().is_client_error()
                    || resp.status().is_server_error()
                {
                    let backup_error = resp.error_for_status_ref().unwrap_err();
                    if resp.status().is_server_error() {
                        return Err(backup_error.into());
                    }
                    if let Ok(error) = resp.json().await {
                        return Err(ErrorKind::LabrinthError(error).into());
                    }
                    return Err(backup_error.into());
                }

                let bytes = if let Some((bar, total)) = &loading_bar {
                    let length = resp.content_length();
                    use futures::StreamExt;
                    let mut stream = resp.bytes_stream();
                    let mut bytes = Vec::new();
                    let mut stream_error = None;
                    while let Some(item) = stream.next().await {
                        let chunk = match item {
                            Ok(chunk) => chunk,
                            Err(error) => {
                                stream_error = Some(error);
                                break;
                            }
                        };
                        bytes.extend_from_slice(&chunk);
                        let progress = length.map_or(0.0, |total_size| {
                            (chunk.len() as f64 / total_size as f64) * total
                        });
                        emit_loading_with_bytes(
                            bar,
                            progress,
                            chunk.len() as u64,
                            None,
                        )?;
                    }

                    if let Some(error) = stream_error {
                        Err(error)
                    } else {
                        if length.is_none() {
                            emit_loading(bar, *total, None)?;
                        }
                        Ok(bytes::Bytes::from(bytes))
                    }
                } else {
                    resp.bytes().await
                };

                match bytes {
                    Ok(bytes) => {
                        if let Some(sha1) = sha1 {
                            let hash = sha1_async(bytes.clone()).await?;
                            if &*hash != sha1 {
                                if attempt <= FETCH_ATTEMPTS {
                                    wait_before_fetch_retry(
                                        attempt,
                                        url,
                                        format!(
                                            "SHA-1 mismatch: expected {sha1}, got {hash}"
                                        ),
                                    )
                                    .await;
                                    continue;
                                } else {
                                    return Err(ErrorKind::HashError(
                                        sha1.to_string(),
                                        hash,
                                    )
                                    .into());
                                }
                            }
                        }

                        tracing::trace!("Done downloading URL {url}");

                        if is_api_url {
                            GLOBAL_FETCH_FENCE.record_ok();
                        }

                        return Ok(bytes);
                    }
                    Err(error) if attempt <= FETCH_ATTEMPTS => {
                        wait_before_fetch_retry(
                            attempt,
                            url,
                            format!("{error:?}"),
                        )
                        .await;
                        continue;
                    }
                    Err(error) => return Err(error.into()),
                }
            }
            Err(error) if attempt <= FETCH_ATTEMPTS => {
                wait_before_fetch_retry(attempt, url, format!("{error:?}"))
                    .await;
                continue;
            }
            Err(err) => {
                return Err(err.into());
            }
        }
    }

    unreachable!()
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
        let bases = ["https://api.example.invalid/v2/", "https://api.example.invalid/v3/"];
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
