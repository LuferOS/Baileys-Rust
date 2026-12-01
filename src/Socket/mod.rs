#[path = "Client/mod.rs"]
pub mod client;
pub mod business;
pub mod chats;
pub mod communities;
pub mod groups;
pub mod messages_recv;
pub mod messages_send;
pub mod mex;
pub mod newsletter;
#[allow(clippy::module_inception)]
pub mod socket;
pub mod subbots;
pub mod usync;

pub use business::*;
pub use chats::*;
pub use client::*;
pub use communities::*;
pub use groups::*;
pub use messages_recv::*;
pub use messages_send::*;
pub use mex::*;
pub use newsletter::*;
pub use socket::*;
pub use subbots::*;
pub use usync::*;
