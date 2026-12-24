//! Theseus utility functions
pub mod fetch;
pub mod io;
pub mod jre;
pub mod network;
pub mod offline_skin_server;
pub mod platform;
pub mod paths;
pub mod utils; // This code is modified by AstralRinth
pub mod protocol_version;
pub mod rpc;
pub mod server_ping;

#[cfg(target_os = "windows")]
mod windows_proxy;
