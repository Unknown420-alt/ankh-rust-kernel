//! HTTP/1.1 Client for ANKH Kernel
//! Supports basic GET requests for fetching web pages

use crate::kernel::net::{tcp_connect, tcp_send, tcp_recv, tcp_close, IpAddress};

/// HTTP response
pub struct HttpResponse {
    pub status: u16,
    pub headers: [HttpHeader; 32],
    pub header_count: usize,
    pub body: [u8; 8192],
    pub body_len: usize,
}

pub struct HttpHeader {
    pub name: [u8; 64],
    pub value: [u8; 256],
    pub name_len: usize,
    pub value_len: usize,
}

impl HttpResponse {
    pub fn new() -> Self {
        HttpResponse {
            status: 0,
            headers: [HttpHeader {
                name: [0u8; 64],
                value: [0u8; 256],
                name_len: 0,
                value_len: 0,
            }; 32],
            header_count: 0,
            body: [0u8; 8192],
            body_len: 0,
        }
    }
}

/// Fetch a URL via HTTP GET
pub fn http_get(url: &str) -> Option<HttpResponse> {
    // Parse URL: http://host/path
    let url = url.trim_start_matches("http://");
    let (host, path) = match url.find('/') {
        Some(pos) => (&url[..pos], &url[pos..]),
        None => (url, "/"),
    };

    // Resolve hostname
    let ip = crate::kernel::net::dns_resolve(host)?;
    let port = 80u16;

    // Connect
    let conn_id = tcp_connect(ip, port)?;

    // Build HTTP request
    let mut req = [0u8; 512];
    let mut pos = 0;
    let method = b"GET ";
    let http_ver = b" HTTP/1.1\r\nHost: ";
    let end = b"\r\nConnection: close\r\n\r\n";

    // Method
    for &b in method {
        if pos < req.len() { req[pos] = b; pos += 1; }
    }
    // Path
    for &b in path.as_bytes() {
        if pos < req.len() { req[pos] = b; pos += 1; }
    }
    // HTTP version
    for &b in http_ver {
        if pos < req.len() { req[pos] = b; pos += 1; }
    }
    // Host
    for &b in host.as_bytes() {
        if pos < req.len() { req[pos] = b; pos += 1; }
    }
    // End
    for &b in end {
        if pos < req.len() { req[pos] = b; pos += 1; }
    }

    // Send request
    tcp_send(conn_id, &req[..pos])?;

    // Receive response
    let mut resp = HttpResponse::new();
    let mut buf = [0u8; 4096];
    let mut total = 0;

    loop {
        let n = tcp_recv(conn_id, &mut buf);
        if n == 0 { break; }
        let copy_len = n.min(resp.body.len() - total);
        resp.body[total..total + copy_len].copy_from_slice(&buf[..copy_len]);
        total += copy_len;
        if total >= resp.body.len() { break; }
    }
    resp.body_len = total;

    // Parse status code from response
    if total >= 12 {
        // HTTP/1.1 200 OK
        if resp.body[9] >= b'0' && resp.body[9] <= b'9' &&
           resp.body[10] >= b'0' && resp.body[10] <= b'9' &&
           resp.body[11] >= b'0' && resp.body[11] <= b'9' {
            resp.status = ((resp.body[9] - b'0') as u16) * 100
                        + ((resp.body[10] - b'0') as u16) * 10
                        + ((resp.body[11] - b'0') as u16);
        }
    }

    tcp_close(conn_id);
    Some(resp)
}

/// Extract the HTML body from an HTTP response (skip headers)
pub fn extract_body(resp: &HttpResponse) -> &[u8] {
    // Find the end of headers (\r\n\r\n)
    for i in 0..resp.body_len.saturating_sub(3) {
        if resp.body[i] == b'\r' && resp.body[i+1] == b'\n' &&
           resp.body[i+2] == b'\r' && resp.body[i+3] == b'\n' {
            return &resp.body[i+4..resp.body_len];
        }
    }
    &resp.body[..resp.body_len]
}
