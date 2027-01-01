//! Écrans de l'application : profil du joueur, box (monstres), inventaires
//! (runes / artefacts / reliques) et écran d'optimisation.
//!
//! Toutes les données proviennent du [`model::PlayerBox`] importé.
//! La navigation entre ces écrans est gérée par [`crate::screen_menu`].

pub mod artifacts;
pub mod effects;
pub mod helpers;
pub mod monsters;
pub mod monster_detail;
pub mod optimizer;
pub mod profil;
pub mod relics;
pub mod runes;

pub use artifacts::ArtifactsScreen;
pub use monsters::BoxScreen;
pub use monster_detail::MonsterDetailScreen;
pub use optimizer::OptimizerScreen;
pub use profil::ProfilScreen;
pub use relics::RelicsScreen;
pub use runes::RunesScreen;
