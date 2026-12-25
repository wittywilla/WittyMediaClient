//! The server's answers about private connections, as its contract has them (`p2p` in its API).
//!
//! An invite's link is a way in for as long as it lasts, so an [`Invite`] is never written to the log.

pub use witty_client_api::types::{
    P2pDevice as Device, P2pInfo as Info, P2pInvite as Invite, P2pJoin as Joining,
};
