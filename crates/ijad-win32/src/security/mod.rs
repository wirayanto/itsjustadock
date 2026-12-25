//! Windows user SID discovery and SDDL security descriptors.

pub mod sid;

#[cfg(windows)]
pub use sid::{SecurityDescriptor, current_user_ipc_endpoint, current_user_sid};
pub use sid::{canonicalize_sid, owner_only_sddl_for_sid};
