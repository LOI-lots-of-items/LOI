//! The server side of cheat mode: the client knows by itself whether its player is in creative,
//! but not whether they have operator rights. The server tells it through a payload of ours
//! (`loi:can_give`) whenever that changes. The payload is optional: a server without LOI
//! accepts the client, which then only gives items in creative.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use mod_api::{PayloadId, Registrar, ServerHost, ToClient};

use crate::client::Client;

/// The permission level of `/give` in vanilla.
const GIVE_LEVEL: u8 = 2;
/// Permissions are checked again once per second.
const EVERY: u32 = 20;

static CAN_GIVE: OnceLock<ToClient<bool>> = OnceLock::new();

pub fn register(r: &mut dyn Registrar, client: Arc<Client>) {
    let mut payloads = r.payload_handlers();
    let mut view = payloads.registrar("1").optional();
    let token = view.play_to_client_typed::<bool>(PayloadId("loi:can_give".into()), move |allowed, _| {
        client.set_server_gives(allowed);
        Ok(())
    });
    let _ = CAN_GIVE.set(token);
}

#[derive(Default)]
pub struct Server {
    /// What each player has already been told.
    told: Mutex<HashMap<u128, bool>>,
    ticks: AtomicU32,
}

impl Server {
    /// Once per second: tells the players whose rights have changed whether they can give
    /// themselves items. A refused send (a client without LOI, or not ready yet) is retried.
    pub fn tick(&self, host: &mut dyn ServerHost) {
        if !self.ticks.fetch_add(1, Ordering::Relaxed).is_multiple_of(EVERY) {
            return;
        }
        let Some(channel) = CAN_GIVE.get() else { return };
        let mut told = self.told.lock().unwrap_or_else(|poison| poison.into_inner());
        for player in host.players().server_players() {
            let allowed = player.permission_level(&*host).is_some_and(|level| level >= GIVE_LEVEL);
            if told.get(&player.uuid()) == Some(&allowed) {
                continue;
            }
            if channel.send(host, player, &allowed).is_ok() {
                told.insert(player.uuid(), allowed);
            }
        }
    }

    /// The player joins or leaves: they will have to be told again.
    pub fn forget(&self, player: u128) {
        self.told.lock().unwrap_or_else(|poison| poison.into_inner()).remove(&player);
    }
}
