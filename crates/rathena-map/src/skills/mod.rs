//! Skill-Verhaltens-Logik (SkillBehavior) und zentrale SkillRegistry.
//!
//! Stellt pro Skill-ID ein `dyn SkillBehavior` bereit, das Cast-Voraussetzungen,
//! Verzögerungen, Ausführung, Boden-Unit-Ticks und Splash-Effekte kapselt.
//! Die konkreten Skill-Implementierungen leben in den Klassen-Modulen
//! (`novice`, `swordman`, `mage`, `archer`, `acolyte`, `merchant`, `thief`).

pub mod acolyte;
pub mod archer;
pub mod behavior;
pub mod executor;
pub mod mage;
pub mod merchant;
pub mod novice;
pub mod registry;
pub mod swordman;
pub mod thief;

pub use behavior::*;
pub use executor::SkillExecutor;
pub use registry::*;
