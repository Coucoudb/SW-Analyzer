//! Global UI state: the imported player box, the current screen, the
//! optimizer session (team + locked runes) and the WASM worker pool (step 5).

use leptos::prelude::*;
use model::PlayerBox;

use crate::team::OptimizerState;
use crate::worker::WorkerPool;

/// Which screen is shown in the main panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Screen {
    #[default]
    Import,
    Profil,
    Box,
    Runes,
    Artefacts,
    Reliques,
    Optimiseur,
}

impl Screen {
    pub fn label(self) -> &'static str {
        match self {
            Screen::Import => "Importer",
            Screen::Profil => "Profil",
            Screen::Box => "Box",
            Screen::Runes => "Runes",
            Screen::Artefacts => "Artefacts",
            Screen::Reliques => "Reliques",
            Screen::Optimiseur => "Optimiseur",
        }
    }

    pub fn all() -> &'static [Screen] {
        &[
            Screen::Profil,
            Screen::Box,
            Screen::Runes,
            Screen::Artefacts,
            Screen::Reliques,
            Screen::Optimiseur,
        ]
    }
}

/// Shared application state, provided at the root.
#[derive(Clone)]
pub struct AppState {
    /// The parsed SWEX export; `None` until a file is imported.
    pub box_: RwSignal<Option<PlayerBox>>,
    /// Current screen.
    pub screen: RwSignal<Screen>,
    /// Last import error message (if any).
    pub import_error: RwSignal<Option<String>>,
    /// `crossOriginIsolated` flag (COOP/COEP served or not).
    pub isolated: bool,
    /// Optimizer session (team, locked runes, last results).
    pub opt: OptimizerState,
    /// WASM worker pool (step 5): rayon threads on a SharedArrayBuffer when
    /// `isolated` is true, mono-thread fallback otherwise.
    pub pool: WorkerPool,
}

impl AppState {
    pub fn new(isolated: bool) -> Self {
        // Initialise the rayon worker pool when the page is cross-origin
        // isolated (COOP/COEP). Falls back to mono-thread silently otherwise.
        let pool = WorkerPool::init();
        Self {
            box_: RwSignal::new(None),
            screen: RwSignal::new(Screen::Import),
            import_error: RwSignal::new(None),
            isolated,
            opt: OptimizerState::new(),
            pool,
        }
    }

    /// Called once a SWEX JSON text has been read and parsed successfully.
    pub fn set_box(&self, bx: PlayerBox) {
        self.import_error.set(None);
        self.screen.set(Screen::Profil);
        self.box_.set(Some(bx));
    }

    pub fn set_import_error(&self, msg: String) {
        self.import_error.set(Some(msg));
    }
}
