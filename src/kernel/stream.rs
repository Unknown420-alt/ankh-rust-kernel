//! Token Streaming for ANKH Kernel
//!
//! This module provides token streaming between agents.
//! Token streams are ring buffers that allow agents to stream
//! generated tokens to other agents or to user-space consumers.
//! This is the core mechanism for real-time LLM output delivery.

use core::option::Option;

/// Maximum number of concurrent token streams
const MAX_STREAMS: usize = 512;

/// Token stream buffer size (4KB ring buffer)
const STREAM_BUFFER_SIZE: usize = 4096;

/// Stream ID - unique identifier for each token stream
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct StreamId(pub u64);

impl StreamId {
    /// Create a new StreamId
    pub const fn new(id: u64) -> Self {
        StreamId(id)
    }

    /// Get the raw ID value
    pub const fn as_u64(&self) -> u64 {
        self.0
    }

    /// Check if this is the null/invalid ID
    pub const fn is_null(&self) -> bool {
        self.0 == 0
    }
}

/// Agent ID import (we'll use a simplified version to avoid circular deps)
use crate::kernel::agent::AgentId;

/// Token stream - ring buffer for streaming tokens between agents
pub struct TokenStream {
    /// Unique stream identifier
    pub id: StreamId,
    /// Agent that produces tokens for this stream
    pub source: AgentId,
    /// Agent that consumes tokens from this stream
    pub sink: AgentId,
    /// Ring buffer for token data
    pub buffer: [u8; STREAM_BUFFER_SIZE],
    /// Read position in the ring buffer
    pub read_pos: usize,
    /// Write position in the ring buffer
    pub write_pos: usize,
    /// Whether the stream has been closed
    pub closed: bool,
    /// Total bytes written to this stream
    pub bytes_written: usize,
    /// Total bytes read from this stream
    pub bytes_read: usize,
    /// Creation timestamp (scheduler ticks)
    pub created_at: u64,
}

impl TokenStream {
    /// Create a new token stream
    pub fn new(id: StreamId, source: AgentId, sink: AgentId, created_at: u64) -> Self {
        TokenStream {
            id,
            source,
            sink,
            buffer: [0u8; STREAM_BUFFER_SIZE],
            read_pos: 0,
            write_pos: 0,
            closed: false,
            bytes_written: 0,
            bytes_read: 0,
            created_at,
        }
    }

    /// Write data to the stream
    /// Returns the number of bytes actually written
    pub fn write(&mut self, data: &[u8]) -> usize {
        if self.closed || data.is_empty() {
            return 0;
        }

        let mut written = 0;

        for &byte in data {
            // Check if buffer is full
            let next_write = (self.write_pos + 1) % STREAM_BUFFER_SIZE;
            if next_write == self.read_pos {
                // Buffer is full, stop writing
                break;
            }

            self.buffer[self.write_pos] = byte;
            self.write_pos = next_write;
            written += 1;
            self.bytes_written += 1;
        }

        written
    }

    /// Read data from the stream
    /// Returns the number of bytes actually read
    pub fn read(&mut self, buf: &mut [u8]) -> usize {
        if buf.is_empty() {
            return 0;
        }

        let mut read = 0;

        for byte in buf.iter_mut() {
            // Check if buffer is empty
            if self.read_pos == self.write_pos {
                break;
            }

            *byte = self.buffer[self.read_pos];
            self.read_pos = (self.read_pos + 1) % STREAM_BUFFER_SIZE;
            read += 1;
            self.bytes_read += 1;
        }

        read
    }

    /// Check if the stream buffer is empty
    pub fn is_empty(&self) -> bool {
        self.read_pos == self.write_pos
    }

    /// Check if the stream buffer is full
    pub fn is_full(&self) -> bool {
        (self.write_pos + 1) % STREAM_BUFFER_SIZE == self.read_pos
    }

    /// Get the number of bytes available to read
    pub fn available_bytes(&self) -> usize {
        if self.write_pos >= self.read_pos {
            self.write_pos - self.read_pos
        } else {
            STREAM_BUFFER_SIZE - self.read_pos + self.write_pos
        }
    }

    /// Get the number of bytes available for writing
    pub fn writable_bytes(&self) -> usize {
        // Reserve one slot to distinguish full from empty
        STREAM_BUFFER_SIZE - 1 - self.available_bytes()
    }

    /// Close the stream (no more writes allowed)
    pub fn close(&mut self) {
        self.closed = true;
    }

    /// Check if the stream is closed
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Peek at the next byte without consuming it
    pub fn peek(&self) -> Option<u8> {
        if self.is_empty() {
            None
        } else {
            Some(self.buffer[self.read_pos])
        }
    }

    /// Reset the stream (clear all data)
    pub fn reset(&mut self) {
        self.read_pos = 0;
        self.write_pos = 0;
        self.bytes_written = 0;
        self.bytes_read = 0;
    }

    /// Get stream utilization as a percentage (0-100)
    pub fn utilization_pct(&self) -> u8 {
        let used = self.available_bytes();
        let total = STREAM_BUFFER_SIZE - 1; // Reserve one slot
        ((used as u64 * 100) / total as u64).min(100) as u8
    }
}

/// Stream table - manages all token streams
pub struct StreamTable {
    /// Fixed-size array of streams
    streams: [Option<TokenStream>; MAX_STREAMS],
    /// Next stream ID to assign
    next_id: u64,
    /// Number of active streams
    active_count: usize,
}

impl StreamTable {
    /// Create a new stream table
    pub const fn new() -> Self {
        StreamTable {
            streams: [const { None }; MAX_STREAMS],
            next_id: 1,
            active_count: 0,
        }
    }

    /// Create a new token stream
    pub fn create(&mut self, source: AgentId, sink: AgentId, tick_count: u64) -> Option<StreamId> {
        // Find an empty slot
        let slot = self.find_empty_slot()?;

        let id = StreamId(self.next_id);
        self.next_id += 1;

        self.streams[slot] = Some(TokenStream::new(id, source, sink, tick_count));
        self.active_count += 1;

        Some(id)
    }

    /// Destroy a token stream
    pub fn destroy(&mut self, id: StreamId) -> bool {
        for i in 0..MAX_STREAMS {
            if let Some(ref stream) = self.streams[i] {
                if stream.id == id {
                    self.streams[i] = None;
                    self.active_count -= 1;
                    return true;
                }
            }
        }
        false
    }

    /// Get a reference to a stream
    pub fn get(&self, id: StreamId) -> Option<&TokenStream> {
        for stream in self.streams.iter() {
            if let Some(ref stream) = stream {
                if stream.id == id {
                    return Some(stream);
                }
            }
        }
        None
    }

    /// Get a mutable reference to a stream
    pub fn get_mut(&mut self, id: StreamId) -> Option<&mut TokenStream> {
        for stream in self.streams.iter_mut() {
            if let Some(ref mut stream) = stream {
                if stream.id == id {
                    return Some(stream);
                }
            }
        }
        None
    }

    /// Get the number of active streams
    pub fn active_count(&self) -> usize {
        self.active_count
    }

    /// Get all streams owned by a specific agent (as source)
    pub fn streams_by_source(&self, agent: AgentId) -> impl Iterator<Item = &TokenStream> {
        self.streams
            .iter()
            .filter_map(move |stream| stream.as_ref().filter(|s| s.source == agent))
    }

    /// Get all streams consumed by a specific agent (as sink)
    pub fn streams_by_sink(&self, agent: AgentId) -> impl Iterator<Item = &TokenStream> {
        self.streams
            .iter()
            .filter_map(move |stream| stream.as_ref().filter(|s| s.sink == agent))
    }

    /// Get all streams for a specific agent (either source or sink)
    pub fn streams_for_agent(&self, agent: AgentId) -> impl Iterator<Item = &TokenStream> {
        self.streams.iter().filter_map(move |stream| {
            stream
                .as_ref()
                .filter(|s| s.source == agent || s.sink == agent)
        })
    }

    /// Get all active streams
    pub fn iter(&self) -> impl Iterator<Item = &TokenStream> {
        self.streams.iter().filter_map(|stream| stream.as_ref())
    }

    /// Close all streams for a specific agent
    pub fn close_streams_for_agent(&mut self, agent: AgentId) -> usize {
        let mut closed = 0;
        for stream in self.streams.iter_mut() {
            if let Some(ref mut stream) = stream {
                if stream.source == agent || stream.sink == agent {
                    if !stream.closed {
                        stream.close();
                        closed += 1;
                    }
                }
            }
        }
        closed
    }

    /// Find an empty slot in the stream table
    fn find_empty_slot(&self) -> Option<usize> {
        for i in 0..MAX_STREAMS {
            if self.streams[i].is_none() {
                return Some(i);
            }
        }
        None
    }
}

/// Global stream table - static initialization
pub static mut STREAM_TABLE: StreamTable = StreamTable::new();

/// Initialize the stream system
pub fn init() {
    use crate::kernel::io::early_print;
    early_print("[OK] Token stream system initialized\n");
    early_print("    Max streams: 512\n");
    early_print("    Buffer size: 4KB per stream\n");
}

/// Create a new token stream (safe wrapper)
pub fn create_stream(source: AgentId, sink: AgentId) -> Option<StreamId> {
    unsafe {
        let tick = crate::kernel::agent::AGENT_TABLE.tick_count();
        STREAM_TABLE.create(source, sink, tick)
    }
}

/// Destroy a token stream (safe wrapper)
pub fn destroy_stream(id: StreamId) -> bool {
    unsafe { STREAM_TABLE.destroy(id) }
}

/// Get a stream (safe wrapper)
pub fn get_stream(id: StreamId) -> Option<&'static TokenStream> {
    unsafe { STREAM_TABLE.get(id) }
}

/// Get a mutable stream (safe wrapper)
pub fn get_stream_mut(id: StreamId) -> Option<&'static mut TokenStream> {
    unsafe { STREAM_TABLE.get_mut(id) }
}

/// Write to a stream (safe wrapper)
pub fn stream_write(id: StreamId, data: &[u8]) -> usize {
    unsafe {
        if let Some(stream) = STREAM_TABLE.get_mut(id) {
            stream.write(data)
        } else {
            0
        }
    }
}

/// Read from a stream (safe wrapper)
pub fn stream_read(id: StreamId, buf: &mut [u8]) -> usize {
    unsafe {
        if let Some(stream) = STREAM_TABLE.get_mut(id) {
            stream.read(buf)
        } else {
            0
        }
    }
}

/// Close a stream (safe wrapper)
pub fn stream_close(id: StreamId) -> bool {
    unsafe {
        if let Some(stream) = STREAM_TABLE.get_mut(id) {
            stream.close();
            true
        } else {
            false
        }
    }
}
