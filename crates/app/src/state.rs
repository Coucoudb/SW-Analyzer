//! Global UI state: the imported player box, the current screen, the
//! optimizer session (team + locked runes) and the WASM worker pool (step 5).

use leptos::prelude::*;
use model::PlayerBox;

use crate::team::OptimizerState;
use crate::worker::{invalidate_result_cache, WorkerPool};

/// Which screen is shown in the main panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Screen {
    #[default]
    Import,
    Profil,
    Box,
    /// Page détaillée d'un monstre de la box (atteinte en cliquant sur une
    /// carte de la box). Paramétrée par le `master_id` du monstre.
    MonsterDetail { master_id: u32 },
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
            Screen::MonsterDetail { .. } => "Détail monstre",
            Screen::Runes => "Runes",
            Screen::Artefacts => "Artefacts",
            Screen::Reliques => "Reliques",
            Screen::Optimiseur => "Optimiseur",
        }
    }

    pub fn all() -> &'static [Screen] {
        // `MonsterDetail` n'est pas un écran de navigation directe : on l'atteint
        // en cliquant sur une carte de la box.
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
    /// Optimizer session (team, locked runes, last results).
    pub opt: OptimizerState,
    /// Persistent optimizer worker, initialized once with the application.
    pub _worker_pool: WorkerPool,
}

impl AppState {
    pub fn new() -> Self {
        let opt = OptimizerState::new();
        let worker_pool = WorkerPool::new(opt.clone());
        Self {
            box_: RwSignal::new(None),
            screen: RwSignal::new(Screen::Import),
            import_error: RwSignal::new(None),
            opt,
            _worker_pool: worker_pool,
        }
    }

    /// Called once a SWEX JSON text has been read and parsed successfully.
    pub fn set_box(&self, bx: PlayerBox) {
        invalidate_result_cache();
        self.import_error.set(None);
        self.screen.set(Screen::Profil);
        self.box_.set(Some(bx));
    }

    pub fn set_import_error(&self, msg: String) {
        self.import_error.set(Some(msg));
    }
}
