//! LOI's key bindings, configurable in Options > Controls, like JEI's.

use mod_api::text::TextContent;
use mod_api::{ClientHost, ClientModifiers, KeyConflictContext, KeyRegistration, Registrar, Text};

use crate::MOD_ID;

/// The bits of `modifiers` (GLFW) that matter for a key binding: Shift, Ctrl, Alt.
const MODIFIERS: u32 = 1 | 2 | 4;
pub const SHIFT: u32 = 1;
pub const CONTROL: u32 = 2;
const ALT: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    ShowRecipes,
    ShowUses,
    Bookmark,
    Toggle,
    FocusSearch,
    Back,
    /// The recipe seen before, and the one after it.
    PreviousRecipe,
    NextRecipe,
    /// In the search field: an older search, and a newer one.
    OlderSearch,
    NewerSearch,
}

impl Action {
    const ALL: [Action; 10] = [
        Action::ShowRecipes,
        Action::ShowUses,
        Action::Bookmark,
        Action::Toggle,
        Action::FocusSearch,
        Action::Back,
        Action::PreviousRecipe,
        Action::NextRecipe,
        Action::OlderSearch,
        Action::NewerSearch,
    ];

    fn id(self) -> &'static str {
        match self {
            Action::ShowRecipes => "show_recipes",
            Action::ShowUses => "show_uses",
            Action::Bookmark => "bookmark",
            Action::Toggle => "toggle",
            Action::FocusSearch => "focus_search",
            Action::Back => "back",
            Action::PreviousRecipe => "previous_recipe",
            Action::NextRecipe => "next_recipe",
            Action::OlderSearch => "older_search",
            Action::NewerSearch => "newer_search",
        }
    }

    /// The default key and its modifiers.
    fn default_key(self) -> (&'static str, u32) {
        match self {
            Action::ShowRecipes => ("key.keyboard.r", 0),
            Action::ShowUses => ("key.keyboard.u", 0),
            Action::Bookmark => ("key.keyboard.a", 0),
            Action::Toggle => ("key.keyboard.o", 2),
            Action::FocusSearch => ("key.keyboard.f", 2),
            Action::Back => ("key.keyboard.backspace", 0),
            Action::PreviousRecipe => ("key.keyboard.left", 0),
            Action::NextRecipe => ("key.keyboard.right", 0),
            Action::OlderSearch => ("key.keyboard.up", 0),
            Action::NewerSearch => ("key.keyboard.down", 0),
        }
    }
}

pub fn register(r: &mut dyn Registrar) {
    for action in Action::ALL {
        let (key, modifiers) = action.default_key();
        r.register_key_mapping(
            KeyRegistration::new(action.id(), key)
                .label(&format!("loi.key.{}", action.id()))
                .modifiers(ClientModifiers::new(modifiers))
                .context(KeyConflictContext::Gui),
        );
    }
}

/// The keys chosen by the player, reread from time to time.
#[derive(Default)]
pub struct Keys {
    bound: Vec<(Action, String, u32)>,
    /// The inventory key (E): it closes the recipe window.
    inventory: Option<String>,
}

impl Keys {
    pub fn read(host: &dyn ClientHost) -> Self {
        let mut keys = Keys::default();
        for bind in host.all_keybinds() {
            if bind.owner.is_empty() && bind.id == "key.inventory" {
                keys.inventory = Some(bind.key.clone());
            }
            if bind.owner != MOD_ID {
                continue;
            }
            if let Some(action) = Action::ALL.into_iter().find(|a| a.id() == bind.id) {
                keys.bound.push((action, bind.key.clone(), bind.modifiers & MODIFIERS));
            }
        }
        keys
    }

    /// The action bound to this key, if there is one.
    pub fn action(&self, key: &str, modifiers: u32) -> Option<Action> {
        let modifiers = modifiers & MODIFIERS;
        let matches = |a: Action, k: &str, m: u32| (k == key && m == modifiers).then_some(a);
        if self.bound.is_empty() {
            return Action::ALL.into_iter().find_map(|a| {
                let (k, m) = a.default_key();
                matches(a, k, m)
            });
        }
        self.bound.iter().find_map(|(a, k, m)| matches(*a, k, *m))
    }

    pub fn is_inventory(&self, key: &str) -> bool {
        key == self.inventory.as_deref().unwrap_or("key.keyboard.e")
    }

    /// An action's key and its modifiers.
    fn binding(&self, action: Action) -> (&str, u32) {
        match self.bound.iter().find(|(a, ..)| *a == action) {
            Some((_, key, modifiers)) => (key, *modifiers),
            None if self.bound.is_empty() => action.default_key(),
            // An action with no key ("key.keyboard.unknown") is not in `bound`.
            None => ("key.keyboard.unknown", 0),
        }
    }

    /// The name of an action's key, as Options > Controls writes it: Horizon names keys by their
    /// position on a QWERTY keyboard, and displays them according to the player's keyboard
    /// (JEI's "A" key is the Q of an AZERTY keyboard).
    pub fn label(&self, host: &dyn ClientHost, action: Action) -> String {
        let (key, modifiers) = self.binding(action);
        let name = host
            .text_string(&Text::new(TextContent::Keybind(key.to_owned())))
            .unwrap_or_else(|_| key.rsplit('.').next().unwrap_or(key).to_uppercase());
        let mut label = String::new();
        for (bit, fallback, lang) in [
            (CONTROL, "Ctrl", "loi.modifier.control"),
            (SHIFT, "Shift", "loi.modifier.shift"),
            (ALT, "Alt", "loi.modifier.alt"),
        ] {
            if modifiers & bit != 0 {
                label.push_str(&host.translate(lang).unwrap_or_else(|| fallback.to_owned()));
                label.push_str(" + ");
            }
        }
        label.push_str(&name);
        label
    }
}
