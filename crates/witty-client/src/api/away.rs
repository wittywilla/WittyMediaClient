//! The calls about private connections: whether the server has them, the devices that may use them, and invites.

use std::time::Duration;

use witty_client_api::Secret;
use witty_client_api::types::{
    EndP2pInvitationQuery, GetP2pQuery, ListP2pDevicesQuery, P2pDeviceNew, P2pInvitation, P2pInvitationAnswer,
    P2pInvitationFile, P2pInvitationFileNew, P2pInviteRequest, P2pJoinRequest, RemoveP2pDeviceQuery,
};

use super::{Api, Failed};
use crate::away::wire::{Device, Info, Invite, Joining};

const PATIENCE: Duration = Duration::from_secs(20);

/// Who an invite is for and what proves that it may be made: for a device that signs in as an administrator, the
/// administrator's password again, and the code of two-step sign-in.
#[derive(Clone, Default)]
pub(crate) struct Proof {
    pub user_id: Option<String>,
    pub password: String,
    pub two_factor_code: String,
    /// The code a television shows.
    pub code: Option<String>,
}

/// A box left empty is left out of the request.
fn filled(words: &str) -> Option<String> {
    (!words.is_empty()).then(|| words.to_owned())
}

impl Api {
    pub(crate) fn away_info(&self, device: &str) -> Result<Info, Failed> {
        let query = GetP2pQuery { device: filled(device) };
        self.attempt_within(PATIENCE, async |client| client.get_p2p(&query).await)
    }

    pub(crate) fn away_devices(&self) -> Result<Vec<Device>, Failed> {
        let query = ListP2pDevicesQuery { all: None };
        let list = self.attempt_within(PATIENCE, async |client| client.list_p2p_devices(&query).await);
        list.map(|list| list.devices)
    }

    /// Puts this device on the list, under the profile it is signed in as.
    pub(crate) fn add_away_device(&self, id: &str, name: &str, platform: &str) -> Result<Device, Failed> {
        let body = P2pDeviceNew { id: id.to_owned(), name: filled(name), platform: filled(platform) };
        self.attempt_within(PATIENCE, async |client| client.add_p2p_device(&body).await)
    }

    /// Takes a device off the list, and with `added` every device it let in too.
    pub(crate) fn remove_away_device(&self, id: &str, added: bool) -> Result<(), Failed> {
        let query = RemoveP2pDeviceQuery { added: added.then_some(true) };
        self.attempt_within(PATIENCE, async |client| client.remove_p2p_device(id, &query).await)
    }

    pub(crate) fn invitations(&self) -> Result<Vec<P2pInvitation>, Failed> {
        let list = self.attempt_within(PATIENCE, async |client| client.list_p2p_invitations().await);
        list.map(|list| list.invitations)
    }

    pub(crate) fn make_invitation_file(&self, body: &P2pInvitationFileNew) -> Result<P2pInvitationFile, Failed> {
        self.attempt_within(PATIENCE, async |client| client.create_p2p_invitation_file(body).await)
    }

    /// Takes an invitation back, and with `devices` those it let in.
    pub(crate) fn end_invitation(&self, id: &str, devices: bool) -> Result<(), Failed> {
        let query = EndP2pInvitationQuery { devices: devices.then_some(true) };
        self.attempt_within(PATIENCE, async |client| client.end_p2p_invitation(id, &query).await)
    }

    pub(crate) fn end_invitations(&self) -> Result<(), Failed> {
        self.attempt_within(PATIENCE, async |client| client.end_p2p_invitations().await)
    }

    /// Lets a waiting device in with the number it shows. Without one it is turned away.
    pub(crate) fn answer_waiting(
        &self,
        invitation: &str,
        device: String,
        number: Option<String>,
    ) -> Result<(), Failed> {
        let body = P2pInvitationAnswer { device, number };
        self.attempt_within(PATIENCE, async |client| client.answer_p2p_invitation(invitation, &body).await)
    }

    pub(crate) fn invite_from_away(&self, proof: &Proof) -> Result<Invite, Failed> {
        let body = P2pInviteRequest {
            user_id: proof.user_id.clone(),
            password: filled(&proof.password).map(Secret::new),
            two_factor_code: filled(&proof.two_factor_code),
        };
        self.attempt_within(PATIENCE, async |client| client.create_p2p_invite(&body).await)
    }

    /// Signs in a television that shows a code.
    pub(crate) fn join_from_away(&self, proof: &Proof) -> Result<Joining, Failed> {
        let body = P2pJoinRequest {
            code: proof.code.clone().unwrap_or_default(),
            user_id: proof.user_id.clone(),
            password: filled(&proof.password).map(Secret::new),
            two_factor_code: filled(&proof.two_factor_code),
        };
        self.attempt_within(PATIENCE, async |client| client.join_p2p(&body).await)
    }
}
