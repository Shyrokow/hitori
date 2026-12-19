//! Lightweight HTTPS/HTTP JSON transport using native Windows WinHTTP (`winhttp.dll`).
//!
//! Advantages for Hitori desktop:
//! - Zero external TLS/HTTP crate bloat and 100% offline-compilable with MSVC Windows SDK.
//! - Uses Windows SChannel TLS 1.3 and system Root CA store automatically.
//! - Respects Windows automatic proxy / VPN for remote APIs while bypassing proxy for `localhost`/`127.0.0.1` (Ollama / LM Studio).
//! - Cleanly mockable via the [`HttpTransport`] trait for offline unit tests.

use serde_json::Value;

/// Raw HTTP response returned by [`HttpTransport`].
#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}

/// Abstraction over HTTP JSON calls so the full agent loop can be unit-tested offline.
pub trait HttpTransport: Send + Sync {
    fn post_json(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        payload: &Value,
    ) -> Result<HttpResponse, String>;

    fn get_json(&self, url: &str, headers: &[(&str, &str)]) -> Result<HttpResponse, String>;
}

/// Parsed URL components for WinHTTP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParsedUrl {
    pub is_https: bool,
    pub host: String,
    pub port: u16,
    pub path_and_query: String,
}

impl ParsedUrl {
    pub fn parse(raw: &str) -> Result<Self, String> {
        let trimmed = raw.trim();
        let (is_https, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
            (true, r)
        } else if let Some(r) = trimmed.strip_prefix("http://") {
            (false, r)
        } else {
            return Err(format!(
                "Некорректный URL «{trimmed}»: должен начинаться с https:// или http://"
            ));
        };

        let (authority, path_and_query) = match rest.find('/') {
            Some(idx) => (&rest[..idx], rest[idx..].to_string()),
            None => (rest, "/".to_string()),
        };

        if authority.is_empty() {
            return Err(format!("Пустой хост в URL «{trimmed}»"));
        }

        // Handle IPv6 `[::1]:11434` or regular `host:port`
        let (host, port) = if let Some(bracket_end) = authority.strip_prefix('[').and_then(|s| s.find(']')) {
            let h = &authority[1..=bracket_end];
            let tail = &authority[bracket_end + 2..];
            let p = if let Some(port_str) = tail.strip_prefix(':') {
                port_str
                    .parse::<u16>()
                    .map_err(|_| format!("Некорректный порт в URL «{trimmed}»"))?
            } else if is_https {
                443
            } else {
                80
            };
            (h.to_string(), p)
        } else if let Some((h, port_str)) = authority.rsplit_once(':') {
            let p = port_str
                .parse::<u16>()
                .map_err(|_| format!("Некорректный порт «{port_str}» в URL «{trimmed}»"))?;
            (h.to_string(), p)
        } else {
            (authority.to_string(), if is_https { 443 } else { 80 })
        };

        Ok(Self {
            is_https,
            host,
            port,
            path_and_query,
        })
    }

    pub fn is_loopback(&self) -> bool {
        let h = self.host.to_ascii_lowercase();
        h == "localhost" || h == "127.0.0.1" || h == "::1" || h.starts_with("127.")
    }
}

/// Default OS-native HTTP transport.
#[derive(Debug, Default, Clone, Copy)]
pub struct NativeHttpTransport;

#[cfg(windows)]
mod winhttp_impl {
    use super::*;
    use core::ffi::c_void;

    type HInternet = *mut c_void;

    const WINHTTP_ACCESS_TYPE_DEFAULT_PROXY: u32 = 0;
    const WINHTTP_ACCESS_TYPE_NO_PROXY: u32 = 1;
    const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
    const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
    const WINHTTP_ADDREQ_FLAG_ADD: u32 = 0x2000_0000;
    const WINHTTP_ADDREQ_FLAG_REPLACE: u32 = 0x8000_0000;
    const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
    const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
    const MAX_RESPONSE_BYTES: usize = 16 * 1024 * 1024;

    #[link(name = "winhttp")]
    unsafe extern "system" {
        fn WinHttpOpen(
            psz_agent_w: *const u16,
            dw_access_type: u32,
            psz_proxy_w: *const u16,
            psz_proxy_bypass_w: *const u16,
            dw_flags: u32,
        ) -> HInternet;
        fn WinHttpSetTimeouts(
            h_internet: HInternet,
            n_resolve_timeout: i32,
            n_connect_timeout: i32,
            n_send_timeout: i32,
            n_receive_timeout: i32,
        ) -> i32;
        fn WinHttpConnect(
            h_session: HInternet,
            pswz_server_name: *const u16,
            n_server_port: u16,
            dw_reserved: u32,
        ) -> HInternet;
        fn WinHttpOpenRequest(
            h_connect: HInternet,
            pwsz_verb: *const u16,
            pwsz_object_name: *const u16,
            pwsz_version: *const u16,
            pwsz_referrer: *const u16,
            ppwsz_accept_types: *const *const u16,
            dw_flags: u32,
        ) -> HInternet;
        fn WinHttpAddRequestHeaders(
            h_request: HInternet,
            lpsz_headers: *const u16,
            dw_headers_length: u32,
            dw_modifiers: u32,
        ) -> i32;
        fn WinHttpSendRequest(
            h_request: HInternet,
            lpsz_headers: *const u16,
            dw_headers_length: u32,
            lp_optional: *const c_void,
            dw_optional_length: u32,
            dw_total_length: u32,
            dw_context: usize,
        ) -> i32;
        fn WinHttpReceiveResponse(h_request: HInternet, lp_reserved: *mut c_void) -> i32;
        fn WinHttpQueryHeaders(
            h_request: HInternet,
            dw_info_level: u32,
            pwsz_name: *const u16,
            lp_buffer: *mut c_void,
            lpdw_buffer_length: *mut u32,
            lpdw_index: *mut u32,
        ) -> i32;
        fn WinHttpQueryDataAvailable(
            h_request: HInternet,
            lpdw_number_of_bytes_available: *mut u32,
        ) -> i32;
        fn WinHttpReadData(
            h_request: HInternet,
            lp_buffer: *mut c_void,
            dw_number_of_bytes_to_read: u32,
            lpdw_number_of_bytes_read: *mut u32,
        ) -> i32;
        fn WinHttpCloseHandle(h_internet: HInternet) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLastError() -> u32;
    }

    struct WinHttpHandle(HInternet);

    impl Drop for WinHttpHandle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(core::iter::once(0)).collect()
    }

    fn format_winhttp_error(context: &str, code: u32, parsed: &ParsedUrl) -> String {
        match code {
            12002 => format!("{context}: превышено время ожидания ответа от {}", parsed.host),
            12007 => format!(
                "{context}: не удалось разрешить адрес «{}» (проверьте интернет или URL)",
                parsed.host
            ),
            12029 => {
                if parsed.is_loopback() {
                    format!(
                        "{context}: локальный сервер {}:{} не отвечает (убедитесь, что Ollama / LM Studio запущен)",
                        parsed.host, parsed.port
                    )
                } else {
                    format!(
                        "{context}: не удалось подключиться к {}:{} (проверьте сеть, VPN или прокси)",
                        parsed.host, parsed.port
                    )
                }
            }
            12175 => format!(
                "{context}: ошибка TLS/SSL при подключении к {} (код 12175)",
                parsed.host
            ),
            _ => format!("{context}: ошибка WinHTTP #{code} ({})", parsed.host),
        }
    }

    pub fn execute_request(
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        body: Option<&[u8]>,
    ) -> Result<HttpResponse, String> {
        let parsed = ParsedUrl::parse(url)?;
        let user_agent = to_wide("Hitori-AI/0.4");

        let access_type = if parsed.is_loopback() {
            WINHTTP_ACCESS_TYPE_NO_PROXY
        } else {
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY
        };

        let mut raw_session = unsafe {
            WinHttpOpen(
                user_agent.as_ptr(),
                access_type,
                core::ptr::null(),
                core::ptr::null(),
                0,
            )
        };
        if raw_session.is_null() && access_type == WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY {
            raw_session = unsafe {
                WinHttpOpen(
                    user_agent.as_ptr(),
                    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                    core::ptr::null(),
                    core::ptr::null(),
                    0,
                )
            };
        }
        if raw_session.is_null() {
            let err = unsafe { GetLastError() };
            return Err(format_winhttp_error("WinHttpOpen", err, &parsed));
        }
        let session = WinHttpHandle(raw_session);

        unsafe {
            // Resolve 10s, Connect 15s, Send 30s, Receive 180s (for reasoning / local models)
            let _ = WinHttpSetTimeouts(session.0, 10_000, 15_000, 30_000, 180_000);
        }

        let host_w = to_wide(&parsed.host);
        let raw_conn = unsafe { WinHttpConnect(session.0, host_w.as_ptr(), parsed.port, 0) };
        if raw_conn.is_null() {
            let err = unsafe { GetLastError() };
            return Err(format_winhttp_error("WinHttpConnect", err, &parsed));
        }
        let conn = WinHttpHandle(raw_conn);

        let method_w = to_wide(method);
        let path_w = to_wide(&parsed.path_and_query);
        let flags = if parsed.is_https {
            WINHTTP_FLAG_SECURE
        } else {
            0
        };
        let raw_req = unsafe {
            WinHttpOpenRequest(
                conn.0,
                method_w.as_ptr(),
                path_w.as_ptr(),
                core::ptr::null(),
                core::ptr::null(),
                core::ptr::null(),
                flags,
            )
        };
        if raw_req.is_null() {
            let err = unsafe { GetLastError() };
            return Err(format_winhttp_error("WinHttpOpenRequest", err, &parsed));
        }
        let req = WinHttpHandle(raw_req);

        for (k, v) in headers {
            let line = format!("{k}: {v}\r\n");
            let line_w = to_wide(&line);
            let ok = unsafe {
                WinHttpAddRequestHeaders(
                    req.0,
                    line_w.as_ptr(),
                    u32::MAX,
                    WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
                )
            };
            if ok == 0 {
                let err = unsafe { GetLastError() };
                return Err(format_winhttp_error("WinHttpAddRequestHeaders", err, &parsed));
            }
        }

        let (body_ptr, body_len) = match body {
            Some(bytes) if !bytes.is_empty() => (bytes.as_ptr() as *const c_void, bytes.len() as u32),
            _ => (core::ptr::null(), 0u32),
        };

        let sent = unsafe {
            WinHttpSendRequest(
                req.0,
                core::ptr::null(),
                0,
                body_ptr,
                body_len,
                body_len,
                0,
            )
        };
        if sent == 0 {
            let err = unsafe { GetLastError() };
            return Err(format_winhttp_error("Отправка запроса", err, &parsed));
        }

        let recv = unsafe { WinHttpReceiveResponse(req.0, core::ptr::null_mut()) };
        if recv == 0 {
            let err = unsafe { GetLastError() };
            return Err(format_winhttp_error("Ожидание ответа", err, &parsed));
        }

        let mut status_code: u32 = 0;
        let mut status_size: u32 = core::mem::size_of::<u32>() as u32;
        let q_ok = unsafe {
            WinHttpQueryHeaders(
                req.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                core::ptr::null(),
                (&mut status_code as *mut u32).cast::<c_void>(),
                &mut status_size,
                core::ptr::null_mut(),
            )
        };
        if q_ok == 0 {
            let err = unsafe { GetLastError() };
            return Err(format_winhttp_error("Чтение HTTP-статуса", err, &parsed));
        }

        let mut out = Vec::new();
        loop {
            let mut avail: u32 = 0;
            if unsafe { WinHttpQueryDataAvailable(req.0, &mut avail) } == 0 {
                let err = unsafe { GetLastError() };
                return Err(format_winhttp_error("Чтение объёма ответа", err, &parsed));
            }
            if avail == 0 {
                break;
            }
            if out.len().saturating_add(avail as usize) > MAX_RESPONSE_BYTES {
                return Err("Ответ LLM-сервера превысил лимит 16 МБ".to_string());
            }
            let mut buf = vec![0u8; avail as usize];
            let mut downloaded: u32 = 0;
            if unsafe {
                WinHttpReadData(
                    req.0,
                    buf.as_mut_ptr().cast::<c_void>(),
                    avail,
                    &mut downloaded,
                )
            } == 0
            {
                let err = unsafe { GetLastError() };
                return Err(format_winhttp_error("Чтение тела ответа", err, &parsed));
            }
            if downloaded == 0 {
                break;
            }
            out.extend_from_slice(&buf[..downloaded as usize]);
        }

        let body_text = String::from_utf8_lossy(&out).into_owned();
        Ok(HttpResponse {
            status: status_code as u16,
            body: body_text,
        })
    }
}

#[cfg(not(windows))]
mod fallback_impl {
    use super::*;

    pub fn execute_request(
        _method: &str,
        _url: &str,
        _headers: &[(&str, &str)],
        _body: Option<&[u8]>,
    ) -> Result<HttpResponse, String> {
        Err("Нативный WinHTTP-транспорт поддерживается только на Windows".to_string())
    }
}

impl HttpTransport for NativeHttpTransport {
    fn post_json(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        payload: &Value,
    ) -> Result<HttpResponse, String> {
        let bytes = serde_json::to_vec(payload)
            .map_err(|e| format!("Ошибка сериализации JSON-запроса: {e}"))?;
        let mut all_headers: Vec<(&str, &str)> = Vec::with_capacity(headers.len() + 1);
        all_headers.push(("Content-Type", "application/json; charset=utf-8"));
        all_headers.extend_from_slice(headers);

        #[cfg(windows)]
        {
            winhttp_impl::execute_request("POST", url, &all_headers, Some(&bytes))
        }
        #[cfg(not(windows))]
        {
            fallback_impl::execute_request("POST", url, &all_headers, Some(&bytes))
        }
    }

    fn get_json(&self, url: &str, headers: &[(&str, &str)]) -> Result<HttpResponse, String> {
        #[cfg(windows)]
        {
            winhttp_impl::execute_request("GET", url, headers, None)
        }
        #[cfg(not(windows))]
        {
            fallback_impl::execute_request("GET", url, headers, None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_https_and_localhost_urls_cleanly() {
        let g = ParsedUrl::parse("https://generativelanguage.googleapis.com/v1/interactions")
            .unwrap();
        assert!(g.is_https);
        assert_eq!(g.host, "generativelanguage.googleapis.com");
        assert_eq!(g.port, 443);
        assert_eq!(g.path_and_query, "/v1/interactions");
        assert!(!g.is_loopback());

        let o = ParsedUrl::parse("http://127.0.0.1:11434/v1/chat/completions").unwrap();
        assert!(!o.is_https);
        assert_eq!(o.host, "127.0.0.1");
        assert_eq!(o.port, 11434);
        assert_eq!(o.path_and_query, "/v1/chat/completions");
        assert!(o.is_loopback());
    }
}
