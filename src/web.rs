//! Web requests (only used for update checks). On Windows they go through
//! Windows' own WinHTTP, so secure connections work without bundling a TLS
//! library; on macOS and Linux through the system's `curl` tool.

pub struct Opts<'a> {
    pub timeout_ms: i32,
    /// Called with the number of bytes received so far (download progress).
    pub on_bytes: Option<&'a mut dyn FnMut(u64)>,
}

pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

const AGENT: &str = "MarkdownStudio/1.0";

fn split_url(url: &str) -> Result<(bool, String, u16, String), String> {
    let (secure, rest) = if let Some(r) = url.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = url.strip_prefix("http://") {
        (false, r)
    } else {
        return Err("address must start with http:// or https://".into());
    };
    let (hostport, path) = match rest.find('/') {
        Some(i) => (&rest[..i], rest[i..].to_string()),
        None => (rest, "/".to_string()),
    };
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse().map_err(|_| "bad port".to_string())?),
        None => (hostport.to_string(), if secure { 443 } else { 80 }),
    };
    Ok((secure, host, port, path))
}

pub fn get(url: &str, timeout_ms: i32) -> Result<Response, String> {
    request(url, Opts { timeout_ms, on_bytes: None })
}

#[cfg(windows)]
pub fn request(url: &str, mut o: Opts) -> Result<Response, String> {
    use windows_sys::Win32::Networking::WinHttp::*;
    let (secure, host, port, path) = split_url(url)?;
    let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let agent = w(AGENT);
    let whost = w(&host);
    let wpath = w(&path);
    let wmethod = w("GET");
    unsafe {
        let mut session =
            WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, std::ptr::null(), std::ptr::null(), 0);
        if session.is_null() {
            session = WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, std::ptr::null(), std::ptr::null(), 0);
        }
        if session.is_null() {
            return Err("could not start a web session".into());
        }
        let t = if o.timeout_ms > 0 { o.timeout_ms } else { 15000 };
        WinHttpSetTimeouts(session, t, t, t, t);
        let conn = WinHttpConnect(session, whost.as_ptr(), port, 0);
        if conn.is_null() {
            WinHttpCloseHandle(session);
            return Err("could not reach the server".into());
        }
        let req = WinHttpOpenRequest(
            conn,
            wmethod.as_ptr(),
            wpath.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            if secure { WINHTTP_FLAG_SECURE } else { 0 },
        );
        let close = || {
            WinHttpCloseHandle(conn);
            WinHttpCloseHandle(session);
        };
        if req.is_null() {
            close();
            return Err("could not prepare the request".into());
        }
        let ok = WinHttpSendRequest(req, std::ptr::null(), 0, std::ptr::null(), 0, 0, 0) != 0
            && WinHttpReceiveResponse(req, std::ptr::null_mut()) != 0;
        if !ok {
            let err = std::io::Error::last_os_error();
            WinHttpCloseHandle(req);
            close();
            return Err(format!("no answer from {} ({})", host, err.raw_os_error().unwrap_or(0)));
        }
        let mut status: u32 = 0;
        let mut size = 4u32;
        WinHttpQueryHeaders(
            req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            std::ptr::null(),
            &mut status as *mut u32 as *mut _,
            &mut size,
            std::ptr::null_mut(),
        );
        let mut body = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut n = 0u32;
            if WinHttpReadData(req, buf.as_mut_ptr() as *mut _, buf.len() as u32, &mut n) == 0 || n == 0 {
                break;
            }
            body.extend_from_slice(&buf[..n as usize]);
            if body.len() > 512 * 1024 * 1024 {
                break;
            }
            if let Some(cb) = o.on_bytes.as_mut() {
                cb(body.len() as u64);
            }
        }
        WinHttpCloseHandle(req);
        close();
        Ok(Response { status: status as u16, body })
    }
}

#[cfg(not(windows))]
pub fn request(url: &str, mut o: Opts) -> Result<Response, String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let _ = split_url(url)?;
    let secs = format!("{}", ((if o.timeout_ms > 0 { o.timeout_ms } else { 15000 }) as f32 / 1000.0).max(1.0));
    let mut child = Command::new("curl")
        .args(["-sS", "-L", "--max-time", &secs, "-A", AGENT, "-o", "-", "-w", "%{stderr}MDSSTATUS:%{http_code}"])
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "the curl tool isn't installed".to_string())?;
    let mut out = child.stdout.take().ok_or("curl output")?;
    let mut body = Vec::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = out.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&buf[..n]);
        if let Some(cb) = o.on_bytes.as_mut() {
            cb(body.len() as u64);
        }
    }
    let mut err = String::new();
    if let Some(mut e) = child.stderr.take() {
        let _ = e.read_to_string(&mut err);
    }
    let _ = child.wait();
    let status = err.rsplit("MDSSTATUS:").next().and_then(|s| s.trim().parse::<u16>().ok()).unwrap_or(0);
    if status == 0 {
        let msg = err.split("MDSSTATUS:").next().unwrap_or("").trim().to_string();
        return Err(if msg.is_empty() { "no answer".into() } else { msg });
    }
    Ok(Response { status, body })
}
