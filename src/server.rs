//! The server side: what a client cannot know by itself, told through optional payloads of ours.
//! A server without LOI accepts the client, which then does without.
//!
//! - `loi:can_give`: whether the player has operator rights, for give mode. The client only knows
//!   that its player is in creative.
//! - `loi:loot`: what mobs and blocks drop (`loot`), as the server loaded it: data packs and the
//!   mods' changes included. Sent when a player joins, and again after `/reload`.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use mod_api::serde_json::Value;
use mod_api::{PayloadCodec, PayloadId, PlayerRef, Registrar, ServerHost, ToClient};

use crate::client::Client;
use crate::loot::{self, Source};

/// The permission level of `/give` in vanilla.
const GIVE_LEVEL: u8 = 2;
/// Permissions are checked again once per second.
const EVERY: u32 = 20;
/// Mobs and blocks per payload: a few dozen kilobytes, far from the size limit of a packet.
const PART: usize = 256;

static CAN_GIVE: OnceLock<ToClient<bool>> = OnceLock::new();
static LOOT: OnceLock<ToClient<LootPart>> = OnceLock::new();

/// A part of what mobs and blocks drop.
#[derive(PayloadCodec)]
pub struct LootPart {
    /// It starts over: what came before is outdated.
    pub first: bool,
    pub last: bool,
    pub sources: Vec<Source>,
}

pub fn register(r: &mut dyn Registrar, client: Arc<Client>) {
    let mut payloads = r.payload_handlers();
    let mut view = payloads.registrar("1").optional();
    let gives = client.clone();
    let token = view.play_to_client_typed::<bool>(PayloadId("loi:can_give".into()), move |allowed, _| {
        gives.set_server_gives(allowed);
        Ok(())
    });
    let _ = CAN_GIVE.set(token);
    let token = view.play_to_client_typed::<LootPart>(PayloadId("loi:loot".into()), move |part, _| {
        client.receive_loot(part.first, part.last, part.sources);
        Ok(())
    });
    let _ = LOOT.set(token);
}

/// What a player has already been told.
#[derive(Default)]
struct Told {
    gives: Option<bool>,
    /// The load of the loot tables they have (`Server::load`).
    loot: u32,
}

#[derive(Default)]
pub struct Server {
    told: Mutex<HashMap<u128, Told>>,
    ticks: AtomicU32,
    /// The loot tables of the load in progress, by id.
    tables: Mutex<BTreeMap<String, Value>>,
    /// What they come down to, and the number of loads so far: 0 before the first one.
    loot: Mutex<Vec<Source>>,
    load: AtomicU32,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poison| poison.into_inner())
}

impl Server {
    /// A loot table is loading, with the changes of the mods before us.
    pub fn table(&self, id: &str, table: &Value) {
        lock(&self.tables).insert(id.to_owned(), table.clone());
    }

    /// Every loot table has loaded: the players will get what they drop.
    pub fn tables_loaded(&self) {
        let tables = std::mem::take(&mut *lock(&self.tables));
        // The game kept the tables of the previous world: so do we.
        if tables.is_empty() {
            return;
        }
        *lock(&self.loot) = loot::read(&tables);
        self.load.fetch_add(1, Ordering::Relaxed);
    }

    /// Once per second: tells the players what they do not know yet. A refused send (a client
    /// without LOI, or not ready yet) is retried.
    pub fn tick(&self, host: &mut dyn ServerHost) {
        if !self.ticks.fetch_add(1, Ordering::Relaxed).is_multiple_of(EVERY) {
            return;
        }
        let load = self.load.load(Ordering::Relaxed);
        let mut told = lock(&self.told);
        for player in host.players().server_players() {
            let told = told.entry(player.uuid()).or_default();
            let allowed = player.permission_level(&*host).is_some_and(|level| level >= GIVE_LEVEL);
            if told.gives != Some(allowed)
                && CAN_GIVE.get().is_some_and(|channel| channel.send(host, player, &allowed).is_ok())
            {
                told.gives = Some(allowed);
            }
            if told.loot != load && self.send_loot(host, player) {
                told.loot = load;
            }
        }
    }

    /// Sends everything mobs and blocks drop; false when a part did not go.
    fn send_loot(&self, host: &mut dyn ServerHost, player: PlayerRef) -> bool {
        let Some(channel) = LOOT.get() else { return false };
        let sources = lock(&self.loot);
        let count = sources.len().div_ceil(PART).max(1);
        (0..count).all(|i| {
            let part = sources.iter().skip(i * PART).take(PART).cloned().collect();
            channel.send(host, player, &LootPart { first: i == 0, last: i + 1 == count, sources: part }).is_ok()
        })
    }

    /// The player joins or leaves: they will have to be told again.
    pub fn forget(&self, player: u128) {
        lock(&self.told).remove(&player);
    }
}
