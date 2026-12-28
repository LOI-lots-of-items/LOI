//! LOI (Lots of Items): every item in the game next to container screens, with their recipes,
//! their uses and bookmarks, like JEI.
//!
//! LOI draws its own panel on the screen (`screen_render_post`) and takes the clicks, scroll
//! and keys aimed at it (`screen_*_pre`). On the server side, it has every recipe sent to the
//! players (`datapack_sync`), including those of the world's data packs and of mod machines, and
//! tells each player what mobs and blocks drop, and whether they may give themselves items
//! (`server`).
//!
//! What no recipe describes has its own tabs: what mobs and blocks drop (`loot`), and what using
//! an item on a block does (`interactions`: waxing copper, stripping logs...).
//!
//! Other mods write nothing for LOI: it reads their recipes, the displays they declare for the
//! recipe book, and their language files (`docs/mods.md`).

mod bookmarks;
mod client;
mod displays;
mod gui;
mod info;
mod interactions;
mod keys;
mod kinds;
#[cfg(test)]
mod lang_tests;
mod layout;
mod loot;
mod mobs;
mod recipes;
mod search;
mod searches;
mod server;
mod settings;
mod shape;
mod transfer;
mod window;

use std::sync::Arc;

use mod_api::{
    ClientHost, ClientPlayerLoggingInEvent, ClientPlayerLoggingOutEvent, ClientResourcesReloadedEvent,
    ClientTickPostEvent, DataLoadContext, DatapackSyncEvent, Flow, Hooks, LootTableLoadEvent, LootTablesAllLoadedEvent,
    PlayerLoggedInEvent, PlayerLoggedOutEvent, RecipesReceivedEvent, Registrar, RegistrationContext,
    RenderTooltipPreEvent, ScreenCharTypedPreEvent, ScreenClosingEvent, ScreenKeyPressedPreEvent,
    ScreenMouseButtonPressedPreEvent, ScreenMouseButtonReleasedPreEvent, ScreenMouseDraggedPreEvent,
    ScreenMouseScrolledPreEvent, ScreenRenderPostEvent, ServerHost, ServerTickEvent, ServerTickPhase,
    SettingChangedEvent,
};

use crate::client::Client;
use crate::server::Server;

/// The mod id, for its settings and key bindings.
pub const MOD_ID: &str = "loi";

#[derive(Default)]
struct Loi {
    client: Arc<Client>,
    server: Server,
}

fn flow(taken: bool) -> Flow {
    if taken { Flow::Cancel } else { Flow::Continue }
}

#[mod_api::horizon_mod]
impl Hooks for Loi {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        settings::register(r);
        keys::register(r);
        server::register(r, self.client.clone());
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if matches!(event.phase, ServerTickPhase::ServerTickEnd { .. }) {
            self.server.tick(host);
        }
    }

    fn player_logged_in(&self, _: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        self.server.forget(event.player);
    }

    fn player_logged_out(&self, _: &mut dyn ServerHost, event: &mut PlayerLoggedOutEvent<'_>) {
        self.server.forget(event.player);
    }

    fn loot_table_load(&self, _: &dyn DataLoadContext, event: &mut LootTableLoadEvent<'_>) {
        self.server.table(event.id, event.table);
    }

    fn loot_tables_all_loaded(&self, _: &mut dyn ServerHost, _: &mut LootTablesAllLoadedEvent) {
        self.server.tables_loaded();
    }

    /// The server sends each player the recipes of every type, not only those of the recipe
    /// book: the client then sees the world's data packs and the mod machines.
    fn datapack_sync(&self, host: &mut dyn ServerHost, event: &mut DatapackSyncEvent<'_>) {
        for kind in host.recipe_types().iter() {
            if !event.recipe_types.contains(kind) {
                event.recipe_types.push(kind.clone());
            }
        }
    }

    fn recipes_received(&self, _: &mut dyn ClientHost, _: &mut RecipesReceivedEvent<'_>) {
        self.client.invalidate();
    }

    fn client_player_logging_in(&self, _: &mut dyn ClientHost, _: &mut ClientPlayerLoggingInEvent) {
        self.client.invalidate();
    }

    fn client_player_logging_out(&self, _: &mut dyn ClientHost, _: &mut ClientPlayerLoggingOutEvent) {
        self.client.clear();
    }

    /// A resource pack can rename items.
    fn client_resources_reloaded(&self, _: &mut dyn ClientHost, _: &mut ClientResourcesReloadedEvent) {
        self.client.invalidate();
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        self.client.tick(host);
    }

    fn setting_changed(&self, host: &mut dyn ClientHost, _: &mut SettingChangedEvent<'_>) {
        self.client.reconfigure(&*host);
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        self.client.draw(host, event.screen, event.draw);
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        flow(self.client.mouse_pressed(host, event.screen, event.button, event.modifiers))
    }

    fn screen_mouse_button_released_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> Flow {
        flow(self.client.mouse_released(host, event.screen, event.button))
    }

    fn screen_mouse_dragged_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseDraggedPreEvent<'_>) -> Flow {
        flow(self.client.mouse_dragged(host, event.screen, event.button))
    }

    fn screen_mouse_scrolled_pre(&self, _: &dyn ClientHost, event: &mut ScreenMouseScrolledPreEvent<'_>) -> Flow {
        flow(self.client.mouse_scrolled(event.screen, event.scroll))
    }

    fn screen_key_pressed_pre(&self, host: &dyn ClientHost, event: &mut ScreenKeyPressedPreEvent<'_>) -> Flow {
        flow(self.client.key_pressed(host, event.screen, event.key, event.modifiers, event.repeat))
    }

    fn screen_char_typed_pre(&self, host: &dyn ClientHost, event: &mut ScreenCharTypedPreEvent<'_>) -> Flow {
        flow(self.client.char_typed(host, event.screen, event.c))
    }

    fn screen_closing(&self, host: &dyn ClientHost, _: &mut ScreenClosingEvent<'_>) {
        self.client.screen_closed(host);
    }

    /// Under the recipe window, the screen does not show the tooltips of its slots.
    fn render_tooltip_pre(&self, _: &dyn ClientHost, _: &mut RenderTooltipPreEvent<'_>) -> Flow {
        flow(self.client.mutes_tooltip())
    }
}
