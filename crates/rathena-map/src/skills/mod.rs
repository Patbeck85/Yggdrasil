//! Skill-Verhaltens-Logik (SkillBehavior) und zentrale SkillRegistry.
//!
//! Stellt pro Skill-ID ein `dyn SkillBehavior` bereit, das Cast-Voraussetzungen,
//! Verzögerungen, Ausführung, Boden-Unit-Ticks und Splash-Effekte kapselt.
//! Die konkreten Skill-Implementierungen leben in den Klassen-Modulen
//! (`novice`, `swordman`, `mage`, `archer`, `acolyte`, `merchant`, `thief`).

pub mod acolyte;
pub mod alchemist;
pub mod archer;
pub mod archetypes;
pub mod assassin;
pub mod auto_factory;
pub mod behavior;
pub mod blacksmith;
pub mod crusader;
pub mod executor;
pub mod fourth_jobs;
pub mod hunter;
pub mod knight;
pub mod mage;
pub mod merchant;
pub mod monk;
pub mod novice;
pub mod performer;
pub mod priest;
pub mod registry;
pub mod rogue;
pub mod sage;
pub mod skill_tree;
pub mod special_skills;
pub mod swordman;
pub mod thief;
pub mod third_jobs;
pub mod wizard;

#[cfg(test)]
mod skill_db_parity_tests;

pub use archetypes::*;
pub use behavior::*;
pub use executor::SkillExecutor;
pub use registry::*;
