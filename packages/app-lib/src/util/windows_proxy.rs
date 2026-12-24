//! Respect the current user's Windows Internet Options, including PAC/WPAD.
use reqwest::Url;
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

type Handle = *mut c_void;
#[repr(C)]
struct IeConfig {
    auto_detect: i32,
    auto_config_url: *mut u16,
    proxy: *mut u16,
    bypass: *mut u16,
}
#[repr(C)]
struct AutoProxyOptions {
    flags: u32,
    detect_flags: u32,
    config_url: *const u16,
    reserved: *mut c_void,
    reserved_flags: u32,
    auto_logon: i32,
}
#[repr(C)]
struct ProxyInfo {
    access_type: u32,
    proxy: *mut u16,
    bypass: *mut u16,
}

#[link(name = "winhttp")]
unsafe extern "system" {
    fn WinHttpGetIEProxyConfigForCurrentUser(config: *mut IeConfig) -> i32;
    fn WinHttpOpen(
        agent: *const u16,
        access_type: u32,
        proxy: *const u16,
        bypass: *const u16,
        flags: u32,
    ) -> Handle;
    fn WinHttpSetTimeouts(
        session: Handle,
        resolve: i32,
        connect: i32,
        send: i32,
        receive: i32,
    ) -> i32;
    fn WinHttpGetProxyForUrl(
        session: Handle,
        url: *const u16,
        options: *mut AutoProxyOptions,
        info: *mut ProxyInfo,
    ) -> i32;
    fn WinHttpCloseHandle(session: Handle) -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalFree(memory: Handle) -> Handle;
}

// WinHTTP allocates these strings with GlobalAlloc; always release them.
fn take_wide_string(ptr: *mut u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    // SAFETY: WinHTTP returns an allocated, NUL-terminated UTF-16 string.
    unsafe {
        let mut len = 0;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        let value =
            String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
        GlobalFree(ptr.cast());
        value
    }
}
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

// A process-wide WinHTTP session preserves the OS's PAC and WPAD caches.
// Store the opaque handle value without dereferencing application memory.
struct Session(usize);
impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0 as Handle);
        }
    }
}
static SESSION: LazyLock<Option<Session>> = LazyLock::new(|| {
    let agent = wide("BlockEra Launcher");
    let handle = unsafe { WinHttpOpen(agent.as_ptr(), 1, null(), null(), 0) };
    if handle.is_null() {
        return None;
    }
    unsafe {
        WinHttpSetTimeouts(handle, 5000, 5000, 5000, 5000);
    }
    Some(Session(handle as usize))
});
type RouteCache =
    Arc<parking_lot::Mutex<HashMap<String, (Instant, Option<Option<String>>)>>>;
#[derive(Clone)]
pub(super) struct SystemProxy {
    auto_detect: bool,
    script_url: String,
    proxy: String,
    bypass: String,
    cache: RouteCache,
}

impl SystemProxy {
    pub(super) fn load() -> Option<Self> {
        let mut config = IeConfig {
            auto_detect: 0,
            auto_config_url: null_mut(),
            proxy: null_mut(),
            bypass: null_mut(),
        };
        // SAFETY: initialized C-layout structure matches WINHTTP_CURRENT_USER_IE_PROXY_CONFIG.
        let success =
            unsafe { WinHttpGetIEProxyConfigForCurrentUser(&mut config) } != 0;
        let result = Self {
            auto_detect: config.auto_detect != 0,
            script_url: take_wide_string(config.auto_config_url),
            proxy: take_wide_string(config.proxy),
            bypass: take_wide_string(config.bypass),
            cache: Arc::default(),
        };
        if success {
            return (result.auto_detect
                || !result.script_url.is_empty()
                || !result.proxy.is_empty())
            .then_some(result);
        }
        // Keep the previous explicit registry-based proxy behavior when the
        // WinHTTP current-user configuration API is unavailable.
        use winreg::{RegKey, enums::HKEY_CURRENT_USER};
        let settings = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings").ok()?;
        let enabled = settings.get_value::<u32, _>("ProxyEnable").ok()? != 0;
        if !enabled {
            return None;
        }
        let proxy = settings.get_value::<String, _>("ProxyServer").ok()?;
        Some(Self {
            auto_detect: false,
            script_url: String::new(),
            proxy,
            bypass: settings.get_value("ProxyOverride").unwrap_or_default(),
            cache: Arc::default(),
        })
    }

    pub(super) fn for_url(&self, url: &Url) -> Option<String> {
        let host = url.host_str()?.trim_matches(['[', ']']);
        if host.eq_ignore_ascii_case("localhost")
            || host
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
        {
            return None;
        }
        // Reqwest 0.12 supplies only scheme + host + port to Proxy::custom.
        // HTTPS PAC matching by origin is also the normal browser privacy
        // behavior; never disclose signed URL parameters to the PAC script.
        // Cache briefly so a stalled WPAD lookup is not repeated for each
        // artifact and to avoid repeatedly blocking the HTTP executor.
        if self.auto_detect || !self.script_url.is_empty() {
            let origin = url.origin().ascii_serialization();
            let cached = self
                .cache
                .lock()
                .get(&origin)
                .filter(|(at, _)| at.elapsed() < Duration::from_secs(60))
                .map(|(_, route)| route.clone());
            let route = if let Some(route) = cached {
                route
            } else {
                let request = Url::parse(&origin).ok()?;
                let resolve = || self.automatic_route(&request);
                let route = if tokio::runtime::Handle::try_current().is_ok_and(
                    |handle| {
                        handle.runtime_flavor()
                            == tokio::runtime::RuntimeFlavor::MultiThread
                    },
                ) {
                    tokio::task::block_in_place(resolve)
                } else {
                    resolve()
                };
                let mut cache = self.cache.lock();
                if cache.len() >= 256 {
                    cache.clear();
                }
                cache.insert(origin, (Instant::now(), route.clone()));
                route
            };
            if let Some(route) = route {
                return route;
            }
        }
        if super::fetch::windows_proxy_bypasses(host, &self.bypass) {
            return None;
        }
        super::fetch::parse_windows_proxy_for_scheme(&self.proxy, url.scheme())
    }

    // Outer None is a system resolution failure; inner None is a deliberate DIRECT.
    fn automatic_route(&self, url: &Url) -> Option<Option<String>> {
        let handle = SESSION.as_ref()?.0 as Handle;
        let script = wide(&self.script_url);
        let mut options = AutoProxyOptions {
            flags: u32::from(self.auto_detect)
                | if self.script_url.is_empty() { 0 } else { 2 },
            detect_flags: if self.auto_detect { 3 } else { 0 },
            config_url: if self.script_url.is_empty() {
                null()
            } else {
                script.as_ptr()
            },
            reserved: null_mut(),
            reserved_flags: 0,
            auto_logon: 0,
        };
        let request = wide(url.as_str());
        let mut info = ProxyInfo {
            access_type: 0,
            proxy: null_mut(),
            bypass: null_mut(),
        };
        // SAFETY: pointers and C-layout structures remain valid.
        let success = unsafe {
            WinHttpGetProxyForUrl(
                handle,
                request.as_ptr(),
                &mut options,
                &mut info,
            )
        } != 0;
        let proxy = take_wide_string(info.proxy);
        let bypass = take_wide_string(info.bypass);
        if !success {
            return None;
        }
        match info.access_type {
            1 => Some(None),
            3 if super::fetch::windows_proxy_bypasses(
                url.host_str()?,
                &bypass,
            ) =>
            {
                Some(None)
            }
            3 => super::fetch::parse_windows_proxy_for_scheme(
                &proxy,
                url.scheme(),
            )
            .map(Some),
            _ => None,
        }
    }
}
