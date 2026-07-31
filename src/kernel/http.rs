//! HTTP Client — Minimal HTTP/1.1 client for LLM API calls
//!
//! Provides HTTP GET/POST with headers, chunked transfer encoding,
//! and streaming response support. Works over plain TCP.
//! Targets OpenAI-compatible API endpoints (Ollama, vLLM, llama.cpp).

use crate::kernel::io::early_print;
use crate::kernel::net;

// ── Constants ────────────────────────────────────────────────

pub const MAX_URL: usize = 256;
pub const MAX_HEADERS: usize = 16;
pub const MAX_HEADER_NAME: usize = 64;
pub const MAX_HEADER_VALUE: usize = 128;
pub const MAX_REQUEST_BODY: usize = 8192;
pub const MAX_RESPONSE_BODY: usize = 16384;
pub const MAX_RESPONSE_LINE: usize = 512;

// ── HTTP Method ──────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HttpMethod {
    Get,
    Post,
}

impl HttpMethod {
    pub fn as_str(&self) -> &'static str {
        match self {
            HttpMethod::Get => "GET",
            HttpMethod::Post => "POST",
        }
    }
}

// ── HTTP Header ──────────────────────────────────────────────

#[derive(Clone, Copy)]
pub struct HttpHeader {
    pub name: [u8; MAX_HEADER_NAME],
    pub name_len: usize,
    pub value: [u8; MAX_HEADER_VALUE],
    pub value_len: usize,
}

impl HttpHeader {
    pub fn new(name: &str, value: &str) -> Self {
        let nb = name.as_bytes();
        let nlen = if nb.len() < MAX_HEADER_NAME { nb.len() } else { MAX_HEADER_NAME - 1 };
        let mut name_buf = [0u8; MAX_HEADER_NAME];
        let mut i = 0;
        while i < nlen { name_buf[i] = nb[i]; i += 1; }

        let vb = value.as_bytes();
        let vlen = if vb.len() < MAX_HEADER_VALUE { vb.len() } else { MAX_HEADER_VALUE - 1 };
        let mut val_buf = [0u8; MAX_HEADER_VALUE];
        i = 0;
        while i < vlen { val_buf[i] = vb[i]; i += 1; }

        HttpHeader { name: name_buf, name_len: nlen, value: val_buf, value_len: vlen }
    }

    pub fn name_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.name[..self.name_len]) }
    }

    pub fn value_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.value[..self.value_len]) }
    }
}

// ── HTTP Request ─────────────────────────────────────────────

pub struct HttpRequest {
    pub method: HttpMethod,
    pub path: [u8; MAX_URL],
    pub path_len: usize,
    pub headers: [HttpHeader; MAX_HEADERS],
    pub header_count: usize,
    pub body: [u8; MAX_REQUEST_BODY],
    pub body_len: usize,
}

impl HttpRequest {
    pub fn new(method: HttpMethod, path: &str) -> Self {
        let pb = path.as_bytes();
        let plen = if pb.len() < MAX_URL { pb.len() } else { MAX_URL - 1 };
        let mut pbuf = [0u8; MAX_URL];
        let mut i = 0;
        while i < plen { pbuf[i] = pb[i]; i += 1; }

        HttpRequest {
            method,
            path: pbuf,
            path_len: plen,
            headers: [HttpHeader { name: [0; MAX_HEADER_NAME], name_len: 0, value: [0; MAX_HEADER_VALUE], value_len: 0 }; MAX_HEADERS],
            header_count: 0,
            body: [0u8; MAX_REQUEST_BODY],
            body_len: 0,
        }
    }

    pub fn add_header(&mut self, name: &str, value: &str) {
        if self.header_count >= MAX_HEADERS { return; }
        self.headers[self.header_count] = HttpHeader::new(name, value);
        self.header_count += 1;
    }

    pub fn set_body(&mut self, body: &str) {
        let bb = body.as_bytes();
        let blen = if bb.len() < MAX_REQUEST_BODY { bb.len() } else { MAX_REQUEST_BODY - 1 };
        self.body_len = blen;
        let mut i = 0;
        while i < blen { self.body[i] = bb[i]; i += 1; }
    }

    /// Serialize request into a buffer for sending over TCP.
    /// Returns bytes written.
    pub fn serialize(&self, buf: &mut [u8]) -> usize {
        let mut pos = 0;

        // Request line: METHOD PATH HTTP/1.1\r\n
        let method = self.method.as_str().as_bytes();
        let path = &self.path[..self.path_len];
        let http_version = b" HTTP/1.1\r\n";

        for &b in method {
            if pos >= buf.len() { return pos; }
            buf[pos] = b; pos += 1;
        }
        if pos < buf.len() { buf[pos] = b' '; pos += 1; }
        for &b in path {
            if pos >= buf.len() { return pos; }
            buf[pos] = b; pos += 1;
        }
        for &b in http_version {
            if pos >= buf.len() { return pos; }
            buf[pos] = b; pos += 1;
        }

        // Headers
        for i in 0..self.header_count {
            let h = &self.headers[i];
            let name = &h.name[..h.name_len];
            let value = &h.value[..h.value_len];

            for &b in name {
                if pos >= buf.len() { return pos; }
                buf[pos] = b; pos += 1;
            }
            if pos < buf.len() { buf[pos] = b':'; pos += 1; }
            if pos < buf.len() { buf[pos] = b' '; pos += 1; }
            for &b in value {
                if pos >= buf.len() { return pos; }
                buf[pos] = b; pos += 1;
            }
            if pos + 1 < buf.len() {
                buf[pos] = b'\r'; buf[pos + 1] = b'\n'; pos += 2;
            }
        }

        // End of headers
        if pos + 2 < buf.len() {
            buf[pos] = b'\r'; buf[pos + 1] = b'\n'; pos += 2;
        }

        // Body
        for i in 0..self.body_len {
            if pos >= buf.len() { return pos; }
            buf[pos] = self.body[i]; pos += 1;
        }

        pos
    }
}

// ── HTTP Response ────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TransferEncoding {
    None,
    Chunked,
    ContentLength,
}

pub struct HttpResponse {
    pub status_code: u16,
    pub status_text: [u8; 64],
    pub status_text_len: usize,
    pub headers: [HttpHeader; MAX_HEADERS],
    pub header_count: usize,
    pub body: [u8; MAX_RESPONSE_BODY],
    pub body_len: usize,
    pub content_length: usize,
    pub transfer_encoding: TransferEncoding,
    pub chunked_complete: bool,
    pub connection_id: u32,
}

impl HttpResponse {
    pub fn new() -> Self {
        HttpResponse {
            status_code: 0,
            status_text: [0u8; 64],
            status_text_len: 0,
            headers: [HttpHeader { name: [0; MAX_HEADER_NAME], name_len: 0, value: [0; MAX_HEADER_VALUE], value_len: 0 }; MAX_HEADERS],
            header_count: 0,
            body: [0u8; MAX_RESPONSE_BODY],
            body_len: 0,
            content_length: 0,
            transfer_encoding: TransferEncoding::None,
            chunked_complete: false,
            connection_id: 0,
        }
    }

    pub fn status_text_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.status_text[..self.status_text_len]) }
    }

    pub fn body_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.body[..self.body_len]) }
    }

    /// Get header value by name (case-insensitive)
    pub fn get_header(&self, name: &str) -> Option<&str> {
        let name_lower = name.as_bytes();
        for i in 0..self.header_count {
            let hname = &self.headers[i].name[..self.headers[i].name_len];
            if hname.len() == name_lower.len() {
                let mut match_ok = true;
                for j in 0..hname.len() {
                    let a = if hname[j] >= b'A' && hname[j] <= b'Z' { hname[j] + 32 } else { hname[j] };
                    let b = if name_lower[j] >= b'A' && name_lower[j] <= b'Z' { name_lower[j] + 32 } else { name_lower[j] };
                    if a != b { match_ok = false; break; }
                }
                if match_ok {
                    return Some(self.headers[i].value_str());
                }
            }
        }
        None
    }

    /// Check if response indicates chunked transfer encoding
    pub fn is_chunked(&self) -> bool {
        self.transfer_encoding == TransferEncoding::Chunked
    }
}

// ── HTTP Client ──────────────────────────────────────────────

pub struct HttpClient {
    pub connected: bool,
    pub conn_id: u32,
    pub host: [u8; 64],
    pub host_len: usize,
    pub port: u16,
}

impl HttpClient {
    pub fn new() -> Self {
        HttpClient {
            connected: false,
            conn_id: 0,
            host: [0u8; 64],
            host_len: 0,
            port: 80,
        }
    }

    /// Connect to a host:port via TCP.
    pub fn connect(&mut self, host: &str, port: u16) -> bool {
        let hb = host.as_bytes();
        let hlen = if hb.len() < 64 { hb.len() } else { 63 };
        self.host[..hlen].copy_from_slice(&hb[..hlen]);
        self.host_len = hlen;
        self.port = port;

        early_print("[HTTP] Connecting to ");
        early_print(host);
        early_print(":");
        let mut port_buf = [0u8; 5];
        let mut v = port;
        let mut pos = 5;
        while v > 0 { pos -= 1; port_buf[pos] = b'0' + (v % 10) as u8; v /= 10; }
        early_print(unsafe { core::str::from_utf8_unchecked(&port_buf[pos..]) });
        early_print("\n");

        // Resolve IP (hardcoded for common hosts, or use DNS)
        let ip = resolve_host(host);

        // TCP connect (real 3-way handshake)
        let ip_addr = net::IpAddress([((ip >> 24) & 0xFF) as u8, ((ip >> 16) & 0xFF) as u8, ((ip >> 8) & 0xFF) as u8, (ip & 0xFF) as u8]);
        match net::tcp_connect(ip_addr, port) {
            Some(conn_id) => {
                self.conn_id = conn_id as u32;
                self.connected = true;
                early_print("[HTTP] Connected, conn_id=");
                early_print_u32(conn_id as u32);
                early_print("\n");
                true
            }
            None => {
                early_print("[HTTP] Connection failed\n");
                false
            }
        }
    }

    /// Send an HTTP request and receive the full response.
    pub fn send_request(&mut self, request: &HttpRequest) -> Option<HttpResponse> {
        if !self.connected {
            early_print("[HTTP] Not connected\n");
            return None;
        }

        // Serialize request
        let mut req_buf = [0u8; MAX_REQUEST_BODY + 512];
        let req_len = request.serialize(&mut req_buf);

        early_print("[HTTP] Sending ");
        early_print_u32(req_len as u32);
        early_print(" bytes\n");

        // Send via TCP
        if !net::tcp_send(self.conn_id as usize, &req_buf[..req_len]) {
            early_print("[HTTP] Send failed\n");
            return None;
        }

        // Receive response
        let mut response = HttpResponse::new();
        response.connection_id = self.conn_id;

        let mut recv_buf = [0u8; 4096];
        let mut total_received = 0;
        let mut header_complete = false;
        let mut body_start = 0;

        // Read response headers
        for _ in 0..50 { // max 50 read attempts
            let received = net::tcp_recv(self.conn_id as usize, &mut recv_buf);
            if received == 0 {
                // Try yielding
                if crate::userspace::syscall_shim::shim_check_preempt() {
                    crate::userspace::syscall_shim::shim_yield();
                }
                continue;
            }

            // Append to internal buffer
            let copy_len = if received < MAX_RESPONSE_BODY - total_received {
                received
            } else {
                MAX_RESPONSE_BODY - total_received
            };

            if !header_complete {
                // Look for \r\n\r\n separator
                let mut search_start = if total_received > 3 { total_received - 3 } else { 0 };
                let mut found = false;

                for i in 0..copy_len {
                    let byte_pos = total_received + i;
                    response.body[byte_pos] = recv_buf[i];
                }
                total_received += copy_len;

                // Check for header end
                for i in search_start..total_received.saturating_sub(3) {
                    if response.body[i] == b'\r'
                        && response.body[i + 1] == b'\n'
                        && response.body[i + 2] == b'\r'
                        && response.body[i + 3] == b'\n'
                    {
                        body_start = i + 4;
                        header_complete = true;
                        found = true;
                        break;
                    }
                }

                if found {
                    // Copy header bytes to local buffer to avoid borrow conflict
                    let mut header_buf = [0u8; 4096];
                    let hlen = if body_start < 4096 { body_start } else { 4095 };
                    let mut k = 0;
                    while k < hlen { header_buf[k] = response.body[k]; k += 1; }
                    // Parse headers
                    parse_response_headers(&header_buf[..hlen], &mut response);
                    break;
                }
            }
        }

        if !header_complete {
            early_print("[HTTP] Header parsing incomplete\n");
            return Some(response);
        }

        // Parse status line
        let mut header_buf2 = [0u8; 4096];
        let hlen2 = if body_start < 4096 { body_start } else { 4095 };
        let mut k2 = 0;
        while k2 < hlen2 { header_buf2[k2] = response.body[k2]; k2 += 1; }
        parse_status_line(&header_buf2[..hlen2], &mut response);

        // Read body based on transfer encoding
        match response.transfer_encoding {
            TransferEncoding::ContentLength => {
                let remaining = response.content_length.saturating_sub(total_received - body_start);
                let mut body_received = total_received - body_start;

                // Copy body data already received
                if body_start < total_received {
                    let available = total_received - body_start;
                    let copy = if available < MAX_RESPONSE_BODY { available } else { MAX_RESPONSE_BODY };
                    // Body is already in response.body from header parse
                    response.body_len = copy;
                }

                // Read remaining body
                while body_received < response.content_length && body_received < MAX_RESPONSE_BODY {
                    let received = net::tcp_recv(self.conn_id as usize, &mut recv_buf);
                    if received == 0 {
                        if crate::userspace::syscall_shim::shim_check_preempt() {
                            crate::userspace::syscall_shim::shim_yield();
                        }
                        continue;
                    }
                    let copy = if received < MAX_RESPONSE_BODY - body_received {
                        received
                    } else {
                        MAX_RESPONSE_BODY - body_received
                    };
                    let offset = body_start + body_received;
                    if offset + copy <= MAX_RESPONSE_BODY {
                        for i in 0..copy {
                            response.body[body_received + i] = recv_buf[i];
                        }
                    }
                    body_received += copy;
                    response.body_len = body_received;
                }
            }
            TransferEncoding::Chunked => {
                // Read chunked response
                let mut body_buf = [0u8; MAX_RESPONSE_BODY];
                let mut body_pos = 0;

                loop {
                    let received = net::tcp_recv(self.conn_id as usize, &mut recv_buf);
                    if received == 0 {
                        if crate::userspace::syscall_shim::shim_check_preempt() {
                            crate::userspace::syscall_shim::shim_yield();
                        }
                        continue;
                    }

                    // Process chunks
                    let mut i = 0;
                    while i < received {
                        // Read chunk size (hex until \r\n)
                        let mut chunk_size: usize = 0;
                        let mut size_start = i;
                        while i < received && recv_buf[i] != b'\r' {
                            let digit = recv_buf[i];
                            chunk_size = chunk_size * 16 + if digit >= b'0' && digit <= b'9' { (digit - b'0') as usize } else if digit >= b'a' && digit <= b'f' { (digit - b'a' + 10) as usize } else if digit >= b'A' && digit <= b'F' { (digit - b'A' + 10) as usize } else { break; };
                            i += 1;
                        }
                        if i + 1 < received { i += 2; } // skip \r\n

                        if chunk_size == 0 {
                            response.chunked_complete = true;
                            break;
                        }

                        // Read chunk data
                        let mut remaining = chunk_size;
                        while remaining > 0 && i < received {
                            let copy = if remaining < received - i { remaining } else { received - i };
                            let end = if body_pos + copy < MAX_RESPONSE_BODY { body_pos + copy } else { MAX_RESPONSE_BODY };
                            let actual = end - body_pos;
                            let mut j = 0;
                            while j < actual {
                                body_buf[body_pos + j] = recv_buf[i + j];
                                j += 1;
                            }
                            body_pos += actual;
                            i += actual;
                            remaining -= actual;
                        }
                        // Skip \r\n after chunk
                        if i + 1 < received { i += 2; }
                    }

                    // Copy to response
                    response.body_len = body_pos;
                    let mut j = 0;
                    while j < body_pos && j < MAX_RESPONSE_BODY {
                        response.body[j] = body_buf[j];
                        j += 1;
                    }

                    if response.chunked_complete { break; }
                }
            }
            TransferEncoding::None => {
                // No body expected, or read until connection closes
                response.body_len = total_received.saturating_sub(body_start);
                if body_start < total_received && body_start < MAX_RESPONSE_BODY {
                    // Move body to start
                    let body_len = response.body_len;
                    let mut temp = [0u8; MAX_RESPONSE_BODY];
                    let mut j = 0;
                    while j < body_len {
                        temp[j] = response.body[body_start + j];
                        j += 1;
                    }
                    response.body = temp;
                }
            }
        }

        Some(response)
    }

    /// Disconnect from the server.
    pub fn disconnect(&mut self) {
        if self.connected {
            net::tcp_close(self.conn_id as usize);
            self.connected = false;
            early_print("[HTTP] Disconnected\n");
        }
    }
}

// ── Helpers ──────────────────────────────────────────────────

fn early_print_u32(n: u32) {
    if n == 0 {
        early_print("0");
        return;
    }
    let mut buf = [0u8; 10];
    let mut pos = 10;
    let mut v = n;
    while v > 0 { pos -= 1; buf[pos] = b'0' + (v % 10) as u8; v /= 10; }
    early_print(unsafe { core::str::from_utf8_unchecked(&buf[pos..]) });
}

/// Resolve hostname to IP address.
/// Uses hardcoded mappings for common hosts + DNS fallback.
fn resolve_host(host: &str) -> u32 {
    // Hardcoded mappings for testing
    match host {
        "localhost" | "127.0.0.1" => (127 << 24) | (0 << 16) | (0 << 8) | 1,
        "10.0.2.2" => (10 << 24) | (0 << 16) | (2 << 8) | 2, // QEMU host
        "10.0.2.15" => (10 << 24) | (0 << 16) | (2 << 8) | 15,
        "api.openai.com" => (104 << 24) | (18 << 16) | (2 << 8) | 15, // OpenAI
        "localhost:11434" | "127.0.0.1:11434" => (127 << 24) | (0 << 16) | (0 << 8) | 1,
        _ => {
            // Try DNS lookup
            early_print("[HTTP] Resolving ");
            early_print(host);
            early_print(" via DNS...\n");
            match net::dns_resolve(host) {
                Some(ip) => ip,
                None => {
                    // Fallback to localhost
                    early_print("[HTTP] DNS failed, using localhost\n");
                    (127 << 24) | (0 << 16) | (0 << 8) | 1
                }
            }
        }
    }
}

/// Parse HTTP status line from raw header bytes.
fn parse_status_line(headers: &[u8], response: &mut HttpResponse) {
    // Status line: HTTP/1.1 200 OK\r\n
    let mut i = 0;

    // Skip "HTTP/x.x "
    while i < headers.len() && headers[i] != b' ' { i += 1; }
    if i < headers.len() { i += 1; } // skip space

    // Read status code (3 digits)
    let mut code: u16 = 0;
    while i < headers.len() && headers[i] >= b'0' && headers[i] <= b'9' {
        code = code * 10 + (headers[i] - b'0') as u16;
        i += 1;
    }
    response.status_code = code;

    // Skip space
    if i < headers.len() && headers[i] == b' ' { i += 1; }

    // Read status text until \r\n
    let mut text_len = 0;
    while i < headers.len() && headers[i] != b'\r' && text_len < 63 {
        response.status_text[text_len] = headers[i];
        text_len += 1;
        i += 1;
    }
    response.status_text_len = text_len;
}

/// Parse response headers from raw header bytes.
fn parse_response_headers(header_bytes: &[u8], response: &mut HttpResponse) {
    let mut i = 0;
    let mut first_line = true;

    while i < header_bytes.len() {
        // Find end of line
        let line_start = i;
        while i < header_bytes.len() && header_bytes[i] != b'\n' { i += 1; }
        let line_end = if i > 0 && header_bytes[i - 1] == b'\r' { i - 1 } else { i };
        if i < header_bytes.len() { i += 1; } // skip \n

        if line_start >= line_end { continue; }
        let line = &header_bytes[line_start..line_end];

        if first_line {
            first_line = false;
            continue; // Skip status line (already parsed)
        }

        // Parse header: Name: Value
        if let Some(colon_pos) = find_char(line, b':') {
            let name = trim(&line[..colon_pos]);
            let value = trim(&line[colon_pos + 1..]);

            if response.header_count < MAX_HEADERS {
                response.headers[response.header_count] = HttpHeader {
                    name: {
                        let mut buf = [0u8; MAX_HEADER_NAME];
                        let len = if name.len() < MAX_HEADER_NAME { name.len() } else { MAX_HEADER_NAME - 1 };
                        let mut j = 0;
                        while j < len { buf[j] = name[j]; j += 1; }
                        buf
                    },
                    name_len: if name.len() < MAX_HEADER_NAME { name.len() } else { MAX_HEADER_NAME - 1 },
                    value: {
                        let mut buf = [0u8; MAX_HEADER_VALUE];
                        let len = if value.len() < MAX_HEADER_VALUE { value.len() } else { MAX_HEADER_VALUE - 1 };
                        let mut j = 0;
                        while j < len { buf[j] = value[j]; j += 1; }
                        buf
                    },
                    value_len: if value.len() < MAX_HEADER_VALUE { value.len() } else { MAX_HEADER_VALUE - 1 },
                };
                response.header_count += 1;
            }

            // Check for special headers
            if eq_ignore_case(name, b"content-length") {
                response.content_length = parse_usize(value);
                response.transfer_encoding = TransferEncoding::ContentLength;
            } else if eq_ignore_case(name, b"transfer-encoding") && eq_ignore_case(value, b"chunked") {
                response.transfer_encoding = TransferEncoding::Chunked;
            }
        }
    }
}

fn find_char(data: &[u8], ch: u8) -> Option<usize> {
    for (i, &b) in data.iter().enumerate() {
        if b == ch { return Some(i); }
    }
    None
}

fn trim(data: &[u8]) -> &[u8] {
    let mut start = 0;
    while start < data.len() && (data[start] == b' ' || data[start] == b'\t') { start += 1; }
    let mut end = data.len();
    while end > start && (data[end - 1] == b' ' || data[end - 1] == b'\t') { end -= 1; }
    &data[start..end]
}

fn eq_ignore_case(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() { return false; }
    for i in 0..a.len() {
        let ca = if a[i] >= b'A' && a[i] <= b'Z' { a[i] + 32 } else { a[i] };
        let cb = if b[i] >= b'A' && b[i] <= b'Z' { b[i] + 32 } else { b[i] };
        if ca != cb { return false; }
    }
    true
}

fn parse_usize(data: &[u8]) -> usize {
    let mut n: usize = 0;
    for &b in data {
        if b >= b'0' && b <= b'9' {
            n = n * 10 + (b - b'0') as usize;
        }
    }
    n
}

pub fn init() {
    early_print("[HTTP] Client initialized\n");
}
