//! Length-prefixed binary framing codec for `protocol_version = 1` JSON payloads.

pub mod frame;

pub use frame::{
    FRAME_HEADER_LEN, FrameCodec, FrameDecoder, MAX_FRAME_PAYLOAD_BYTES, decode_envelope,
    decode_frame, encode_envelope, encode_frame, read_envelope_opt, read_frame_opt, write_envelope,
    write_frame,
};
