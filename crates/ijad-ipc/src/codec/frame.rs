//! 4-byte little-endian length-prefixed framing codec (`docs/TECHNICAL_DESIGN.md` §8).
//!
//! Wire layout:
//! ```text
//! [u32 little-endian payload_len (1..=1_048_576)][UTF-8 JSON payload]
//! ```
//!
//! Frame length headers are strictly validated **before** allocating payload
//! buffers so hostile or corrupted streams cannot trigger oversized allocations.

use std::io::{ErrorKind, Read, Write};

use crate::error::{IpcError, IpcResult};
use crate::protocol::envelope::IpcEnvelope;

/// Size of the little-endian length prefix header in bytes (`u32`).
pub const FRAME_HEADER_LEN: usize = 4;

/// Hard protocol ceiling for a single IPC frame payload (`1 MiB`).
pub const MAX_FRAME_PAYLOAD_BYTES: usize = 1024 * 1024;

/// Configurable 4-byte little-endian framing codec enforcing a bounded payload cap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameCodec {
    max_payload_bytes: usize,
}

impl Default for FrameCodec {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameCodec {
    /// Creates a [`FrameCodec`] with the standard 1 MiB (`1_048_576` bytes) cap.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            max_payload_bytes: MAX_FRAME_PAYLOAD_BYTES,
        }
    }

    /// Creates a [`FrameCodec`] with a custom maximum payload cap in
    /// `1..=MAX_FRAME_PAYLOAD_BYTES`.
    pub fn with_max_payload_bytes(max_payload_bytes: usize) -> IpcResult<Self> {
        if max_payload_bytes == 0 || max_payload_bytes > MAX_FRAME_PAYLOAD_BYTES {
            return Err(IpcError::Validation {
                field: "max_payload_bytes",
                reason: format!(
                    "frame cap must be within 1..={MAX_FRAME_PAYLOAD_BYTES}, got {max_payload_bytes}"
                ),
            });
        }
        Ok(Self { max_payload_bytes })
    }

    /// Returns the configured maximum payload size in bytes.
    #[must_use]
    pub const fn max_payload_bytes(self) -> usize {
        self.max_payload_bytes
    }

    /// Encodes a raw payload into `[u32 LE len][payload]`.
    pub fn encode_frame(self, payload: &[u8]) -> IpcResult<Vec<u8>> {
        let len_u32 = self.validate_payload_len(payload.len())?;
        let mut out = Vec::with_capacity(FRAME_HEADER_LEN + payload.len());
        out.extend_from_slice(&len_u32.to_le_bytes());
        out.extend_from_slice(payload);
        Ok(out)
    }

    /// Decodes a single complete framed slice `[u32 LE len][payload]`, rejecting
    /// empty frames, oversized headers, truncated frames, and trailing bytes.
    pub fn decode_frame(self, frame: &[u8]) -> IpcResult<&[u8]> {
        if frame.len() < FRAME_HEADER_LEN {
            return Err(IpcError::TruncatedFrame {
                expected_bytes: FRAME_HEADER_LEN,
                actual_bytes: frame.len(),
            });
        }
        let header = [frame[0], frame[1], frame[2], frame[3]];
        let declared_len = u32::from_le_bytes(header) as usize;
        self.validate_declared_len(declared_len)?;

        let body = &frame[FRAME_HEADER_LEN..];
        if body.len() < declared_len {
            return Err(IpcError::TruncatedFrame {
                expected_bytes: declared_len,
                actual_bytes: body.len(),
            });
        }
        if body.len() > declared_len {
            return Err(IpcError::TrailingBytes {
                trailing_bytes: body.len() - declared_len,
            });
        }
        Ok(body)
    }

    /// Validates, serializes, and frames an [`IpcEnvelope`].
    pub fn encode_envelope(self, envelope: &IpcEnvelope) -> IpcResult<Vec<u8>> {
        let json = envelope.to_json_bytes()?;
        self.encode_frame(&json)
    }

    /// Decodes a single framed slice and deserializes + validates the [`IpcEnvelope`].
    pub fn decode_envelope(self, frame: &[u8]) -> IpcResult<IpcEnvelope> {
        let payload = self.decode_frame(frame)?;
        IpcEnvelope::from_json_slice(payload)
    }

    /// Writes a length-prefixed payload frame atomically to `writer` and flushes.
    pub fn write_frame<W: Write>(self, writer: &mut W, payload: &[u8]) -> IpcResult<()> {
        let framed = self.encode_frame(payload)?;
        writer.write_all(&framed)?;
        writer.flush()?;
        Ok(())
    }

    /// Validates, serializes, frames, and writes an [`IpcEnvelope`] to `writer`.
    pub fn write_envelope<W: Write>(self, writer: &mut W, envelope: &IpcEnvelope) -> IpcResult<()> {
        let framed = self.encode_envelope(envelope)?;
        writer.write_all(&framed)?;
        writer.flush()?;
        Ok(())
    }

    /// Reads the next length-prefixed raw payload from `reader`.
    ///
    /// - Returns `Ok(None)` on clean EOF at a frame boundary (0 header bytes read).
    /// - Returns `Err(IpcError::TruncatedFrame)` if EOF occurs mid-header or mid-payload.
    /// - Returns `Err(IpcError::EmptyFrame)` or `Err(IpcError::FrameTooLarge)`
    ///   **before** allocating the payload buffer.
    pub fn read_frame_opt<R: Read>(self, reader: &mut R) -> IpcResult<Option<Vec<u8>>> {
        let mut header = [0u8; FRAME_HEADER_LEN];
        let header_read = read_exact_or_eof(reader, &mut header)?;
        if header_read == 0 {
            return Ok(None);
        }
        if header_read < FRAME_HEADER_LEN {
            return Err(IpcError::TruncatedFrame {
                expected_bytes: FRAME_HEADER_LEN,
                actual_bytes: header_read,
            });
        }

        let declared_len = u32::from_le_bytes(header) as usize;
        self.validate_declared_len(declared_len)?;

        let mut payload = vec![0u8; declared_len];
        let payload_read = read_exact_or_eof(reader, &mut payload)?;
        if payload_read < declared_len {
            return Err(IpcError::TruncatedFrame {
                expected_bytes: declared_len,
                actual_bytes: payload_read,
            });
        }
        Ok(Some(payload))
    }

    /// Reads and decodes the next [`IpcEnvelope`] from `reader`, returning
    /// `Ok(None)` on clean EOF at a frame boundary.
    pub fn read_envelope_opt<R: Read>(self, reader: &mut R) -> IpcResult<Option<IpcEnvelope>> {
        let Some(payload) = self.read_frame_opt(reader)? else {
            return Ok(None);
        };
        IpcEnvelope::from_json_slice(&payload).map(Some)
    }

    fn validate_payload_len(self, len: usize) -> IpcResult<u32> {
        self.validate_declared_len(len)?;
        u32::try_from(len).map_err(|_| IpcError::FrameTooLarge {
            actual_bytes: len,
            max_bytes: self.max_payload_bytes,
        })
    }

    fn validate_declared_len(self, declared_len: usize) -> IpcResult<()> {
        if declared_len == 0 {
            return Err(IpcError::EmptyFrame);
        }
        if declared_len > self.max_payload_bytes {
            return Err(IpcError::FrameTooLarge {
                actual_bytes: declared_len,
                max_bytes: self.max_payload_bytes,
            });
        }
        Ok(())
    }
}

/// Incremental streaming decoder for chunked / overlapped byte streams
/// (e.g. Windows Named Pipes delivering fragmented or coalesced reads).
#[derive(Debug, Clone)]
pub struct FrameDecoder {
    codec: FrameCodec,
    buffer: Vec<u8>,
    max_buffered_bytes: usize,
}

impl Default for FrameDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameDecoder {
    /// Creates an incremental [`FrameDecoder`] with the default 1 MiB frame cap.
    #[must_use]
    pub fn new() -> Self {
        Self::with_codec(FrameCodec::new())
    }

    /// Creates an incremental [`FrameDecoder`] using `codec` and a bounded
    /// internal buffer ceiling (`4 * (max_payload_bytes + FRAME_HEADER_LEN)`).
    #[must_use]
    pub fn with_codec(codec: FrameCodec) -> Self {
        let single_frame_max = codec.max_payload_bytes().saturating_add(FRAME_HEADER_LEN);
        let max_buffered_bytes = single_frame_max.saturating_mul(4);
        Self {
            codec,
            buffer: Vec::new(),
            max_buffered_bytes,
        }
    }

    /// Overrides the maximum pending bytes allowed inside the internal stream buffer.
    pub fn with_max_buffered_bytes(mut self, max_buffered_bytes: usize) -> IpcResult<Self> {
        let min_required = self
            .codec
            .max_payload_bytes()
            .saturating_add(FRAME_HEADER_LEN);
        if max_buffered_bytes < min_required {
            return Err(IpcError::Validation {
                field: "max_buffered_bytes",
                reason: format!(
                    "max_buffered_bytes ({max_buffered_bytes}) must be >= {min_required}"
                ),
            });
        }
        self.max_buffered_bytes = max_buffered_bytes;
        Ok(self)
    }

    /// Appends newly received stream bytes into the decoder buffer, enforcing
    /// the bounded buffer cap to prevent unbounded memory growth.
    pub fn push(&mut self, chunk: &[u8]) -> IpcResult<()> {
        let next_len = self.buffer.len().saturating_add(chunk.len());
        if next_len > self.max_buffered_bytes {
            return Err(IpcError::BufferOverflow {
                buffered_bytes: next_len,
                max_bytes: self.max_buffered_bytes,
            });
        }
        self.buffer.extend_from_slice(chunk);
        Ok(())
    }

    /// Extracts the next complete raw payload frame from the buffer.
    ///
    /// - Returns `Ok(None)` when fewer bytes than a complete frame are buffered.
    /// - Validates the 4-byte header immediately once 4 bytes are available,
    ///   rejecting zero-length or oversized frames before waiting for payload bytes.
    pub fn next_frame(&mut self) -> IpcResult<Option<Vec<u8>>> {
        if self.buffer.len() < FRAME_HEADER_LEN {
            return Ok(None);
        }
        let header = [
            self.buffer[0],
            self.buffer[1],
            self.buffer[2],
            self.buffer[3],
        ];
        let declared_len = u32::from_le_bytes(header) as usize;
        self.codec.validate_declared_len(declared_len)?;

        let Some(total_len) = FRAME_HEADER_LEN.checked_add(declared_len) else {
            return Err(IpcError::FrameTooLarge {
                actual_bytes: declared_len,
                max_bytes: self.codec.max_payload_bytes(),
            });
        };
        if self.buffer.len() < total_len {
            return Ok(None);
        }

        let payload = self.buffer[FRAME_HEADER_LEN..total_len].to_vec();
        self.buffer.drain(..total_len);
        Ok(Some(payload))
    }

    /// Extracts, deserializes, and validates the next complete [`IpcEnvelope`].
    pub fn next_envelope(&mut self) -> IpcResult<Option<IpcEnvelope>> {
        let Some(payload) = self.next_frame()? else {
            return Ok(None);
        };
        IpcEnvelope::from_json_slice(&payload).map(Some)
    }

    /// Returns the number of unconsumed bytes currently buffered.
    #[must_use]
    pub fn buffered_len(&self) -> usize {
        self.buffer.len()
    }

    /// Returns `true` when no partial or queued frame bytes remain in the buffer.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// Clears all buffered bytes (useful when resetting a failed stream).
    pub fn clear(&mut self) {
        self.buffer.clear();
    }
}

/// Encodes a raw payload with the default 1 MiB [`FrameCodec`].
pub fn encode_frame(payload: &[u8]) -> IpcResult<Vec<u8>> {
    FrameCodec::new().encode_frame(payload)
}

/// Decodes a complete framed slice with the default 1 MiB [`FrameCodec`].
pub fn decode_frame(frame: &[u8]) -> IpcResult<&[u8]> {
    FrameCodec::new().decode_frame(frame)
}

/// Serializes and frames an [`IpcEnvelope`] with the default 1 MiB [`FrameCodec`].
pub fn encode_envelope(envelope: &IpcEnvelope) -> IpcResult<Vec<u8>> {
    FrameCodec::new().encode_envelope(envelope)
}

/// Decodes and validates an [`IpcEnvelope`] from a single framed slice.
pub fn decode_envelope(frame: &[u8]) -> IpcResult<IpcEnvelope> {
    FrameCodec::new().decode_envelope(frame)
}

/// Writes a length-prefixed frame to `writer` with the default 1 MiB [`FrameCodec`].
pub fn write_frame<W: Write>(writer: &mut W, payload: &[u8]) -> IpcResult<()> {
    FrameCodec::new().write_frame(writer, payload)
}

/// Serializes, frames, and writes an [`IpcEnvelope`] to `writer`.
pub fn write_envelope<W: Write>(writer: &mut W, envelope: &IpcEnvelope) -> IpcResult<()> {
    FrameCodec::new().write_envelope(writer, envelope)
}

/// Reads the next raw payload frame from `reader` (`Ok(None)` on clean EOF).
pub fn read_frame_opt<R: Read>(reader: &mut R) -> IpcResult<Option<Vec<u8>>> {
    FrameCodec::new().read_frame_opt(reader)
}

/// Reads and validates the next [`IpcEnvelope`] from `reader` (`Ok(None)` on clean EOF).
pub fn read_envelope_opt<R: Read>(reader: &mut R) -> IpcResult<Option<IpcEnvelope>> {
    FrameCodec::new().read_envelope_opt(reader)
}

fn read_exact_or_eof<R: Read>(reader: &mut R, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut total = 0usize;
    while total < buf.len() {
        match reader.read(&mut buf[total..]) {
            Ok(0) => break,
            Ok(n) => total += n,
            Err(err) if err.kind() == ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        }
    }
    Ok(total)
}
