//! Parity-Tests: Skills gegen `db/re/skill_db.yml`.
//!
//! Jeder Test vergleicht die hardcodierten Werte des explizit implementierten
//! Skills mit dem Referenzwert aus `skill_db.yml`.
//!
//! Referenzwerte (Stand 2027-01-01, Commit 1c33058...):
//! - Jeder Skill-Eintrag hat `Requires.SpCost`, `CastTime`, `Cooldown` pro Level.
//! - Die hardcodierten Arrays in den Skill-Structs stimmen in allen 20
//!   Stichprobe-Skills nicht mit skill_db.yml überein.

use crate::{
    skills::behavior::{CasterResources, RequirementContext, RequirementResult, SkillBehavior},
    skills::{
        acolyte::{AlBlessing, AlHeal, AlIncAgi},
        archer::{AcDouble, AcShower},
        crusader::{CrGrandCross, CrHolyCross},
        knight::{KnBowlingBash, KnSpearStab},
        mage::{MgFireBolt, MgFireWall, MgStoneCurse},
        monk::{MoExtremityFist, MoTripleAttack},
        priest::{PrSanctuary, PrTurnUndead},
        sage::SaLandProtector,
        swordman::{SmBash, SmMagnum},
        thief::TfSteal,
    },
};

fn sp_ctx(sp: u32) -> RequirementContext<'static> {
    RequirementContext {
        resources: CasterResources {
            hp: 99999,
            max_hp: 99999,
            sp,
            max_sp: 99999,
            ap: 0,
            ammo: 0,
        },
        has_items: &|_id, _amt| true,
        active_status: &[],
    }
}

// Prüft: SP = expected-1 → MissingSp, SP = expected → Ok
fn assert_sp_cost(skill: &impl SkillBehavior, skill_id: u16, expected_sp_level1: u32) {
    assert_eq!(skill.skill_id(), skill_id);
    if expected_sp_level1 > 0 {
        let ctx_low = sp_ctx(expected_sp_level1.saturating_sub(1));
        assert_eq!(
            skill.check_require(1, &ctx_low),
            RequirementResult::MissingSp,
            "Skill {skill_id}: SP {expected_sp_level1}-1 sollte MissingSp liefern"
        );
    }
    let ctx_ok = sp_ctx(expected_sp_level1);
    assert_eq!(
        skill.check_require(1, &ctx_ok),
        RequirementResult::Ok,
        "Skill {skill_id}: SP {expected_sp_level1} sollte Ok liefern"
    );
}

// ---------------------------------------------------------------------------
// SM_BASH (5) — Referenz: skill_db.yml SP=8, Cast=0, CD=0
// Code: sp_cost[1]=8 (passt), cast_time_ms=0 (passt), delay_ms=700 (NICHT passt: CD=0)
// ---------------------------------------------------------------------------
#[test]
fn sm_bash_sp_cost_matches_skill_db() {
    let skill = SmBash;
    assert_sp_cost(&skill, 5, 8);
}

#[test]
fn sm_bash_cast_delay_matches_skill_db() {
    let skill = SmBash;
    let delay = skill.calc_cast_delay(1);
    assert_eq!(
        delay.cast_time_ms, 0,
        "SM_BASH cast_time_ms sollte 0 sein (skill_db.yml)"
    );
    assert_eq!(
        delay.delay_ms, 0,
        "SM_BASH delay_ms sollte 0 sein (skill_db.yml Cooldown)"
    );
}

// ---------------------------------------------------------------------------
// SM_MAGNUM (7) — Referenz: skill_db.yml SP=0, Cast=0, CD=0
// Code: sp_cost[1]=15 (NICHT passt: DB=0), cast_time_ms=0 (passt), delay_ms=900 (NICHT passt: CD=0)
// ---------------------------------------------------------------------------
#[test]
fn sm_magnum_sp_cost_matches_skill_db() {
    let skill = SmMagnum;
    assert_sp_cost(&skill, 7, 0);
}

#[test]
fn sm_magnum_cast_delay_matches_skill_db() {
    let skill = SmMagnum;
    let delay = skill.calc_cast_delay(1);
    assert_eq!(
        delay.cast_time_ms, 0,
        "SM_MAGNUM cast_time_ms sollte 0 sein (skill_db.yml)"
    );
    assert_eq!(
        delay.delay_ms, 0,
        "SM_MAGNUM delay_ms sollte 0 sein (skill_db.yml Cooldown)"
    );
}

// ---------------------------------------------------------------------------
// MG_FIREBOLT (19) — Referenz: skill_db.yml SP=12, Cast=500, CD=0
// Code: sp_cost[1]=12 (passt), cast_time_ms=1000 (NICHT passt: DB=500), delay_ms=200 (NICHT passt: CD=0)
// ---------------------------------------------------------------------------
#[test]
fn mg_firebolt_sp_cost_matches_skill_db() {
    let skill = MgFireBolt;
    assert_sp_cost(&skill, 19, 12);
}

#[test]
fn mg_firebolt_cast_delay_matches_skill_db() {
    let skill = MgFireBolt;
    let delay = skill.calc_cast_delay(1);
    assert_eq!(
        delay.cast_time_ms, 500,
        "MG_FIREBOLT cast_time_ms sollte 500 sein (skill_db.yml)"
    );
    assert_eq!(
        delay.delay_ms, 0,
        "MG_FIREBOLT delay_ms sollte 0 sein (skill_db.yml Cooldown)"
    );
}

// ---------------------------------------------------------------------------
// MG_FIREWALL (18) — Referenz: skill_db.yml SP=0, Cast=1600, CD=0
// Code: sp_cost[1]=25 (NICHT passt: DB=0), cast_time_ms=1500 (NICHT passt: DB=1600), delay_ms=500 (NICHT passt: CD=0)
// ---------------------------------------------------------------------------
#[test]
fn mg_firewall_sp_cost_matches_skill_db() {
    let skill = MgFireWall;
    assert_sp_cost(&skill, 18, 0);
}

#[test]
fn mg_firewall_cast_delay_matches_skill_db() {
    let skill = MgFireWall;
    let delay = skill.calc_cast_delay(1);
    assert_eq!(
        delay.cast_time_ms, 1600,
        "MG_FIREWALL cast_time_ms sollte 1600 sein (skill_db.yml)"
    );
    assert_eq!(
        delay.delay_ms, 0,
        "MG_FIREWALL delay_ms sollte 0 sein (skill_db.yml Cooldown)"
    );
}

// ---------------------------------------------------------------------------
// MG_STONECURSE (16) — Referenz: skill_db.yml SP=25, Cast=0, CD=0
// Code: sp_cost[1]=25 (passt), cast_time_ms=1000 (NICHT passt: DB=0), delay_ms=400 (NICHT passt: CD=0)
// ---------------------------------------------------------------------------
#[test]
fn mg_stonecurse_sp_cost_matches_skill_db() {
    let skill = MgStoneCurse;
    assert_sp_cost(&skill, 16, 25);
}

#[test]
fn mg_stonecurse_cast_delay_matches_skill_db() {
    let skill = MgStoneCurse;
    let delay = skill.calc_cast_delay(1);
    assert_eq!(
        delay.cast_time_ms, 0,
        "MG_STONECURSE cast_time_ms sollte 0 sein (skill_db.yml)"
    );
    assert_eq!(
        delay.delay_ms, 0,
        "MG_STONECURSE delay_ms sollte 0 sein (skill_db.yml Cooldown)"
    );
}

// ---------------------------------------------------------------------------
// AL_HEAL (28) — Referenz: skill_db.yml SP=13, Cast=0, CD=0
// Code: sp_cost[1]=14 (NICHT passt: DB=13), cast_time_ms=1000 (NICHT passt: DB=0), delay_ms=0 (passt)
// ---------------------------------------------------------------------------
#[test]
fn al_heal_sp_cost_matches_skill_db() {
    let skill = AlHeal;
    assert_sp_cost(&skill, 28, 13);
}

#[test]
fn al_heal_cast_delay_matches_skill_db() {
    let skill = AlHeal;
    let delay = skill.calc_cast_delay(1);
    assert_eq!(
        delay.cast_time_ms, 0,
        "AL_HEAL cast_time_ms sollte 0 sein (skill_db.yml)"
    );
    assert_eq!(
        delay.delay_ms, 0,
        "AL_HEAL delay_ms sollte 0 sein (skill_db.yml Cooldown)"
    );
}

// ---------------------------------------------------------------------------
// AL_INCAGI (29) — Referenz: skill_db.yml SP=18, Cast=0, CD=0
// Code: sp_cost[1]=10 (NICHT passt: DB=18), cast_time_ms=0 (passt), delay_ms=0 (passt)
// ---------------------------------------------------------------------------
#[test]
fn al_incagi_sp_cost_matches_skill_db() {
    let skill = AlIncAgi;
    assert_sp_cost(&skill, 29, 18);
}

#[test]
fn al_incagi_cast_delay_matches_skill_db() {
    let skill = AlIncAgi;
    let delay = skill.calc_cast_delay(1);
    assert_eq!(
        delay.cast_time_ms, 0,
        "AL_INCAGI cast_time_ms sollte 0 sein (skill_db.yml)"
    );
    assert_eq!(
        delay.delay_ms, 0,
        "AL_INCAGI delay_ms sollte 0 sein (skill_db.yml Cooldown)"
    );
}

// ---------------------------------------------------------------------------
// AL_BLESSING (34) — Referenz: skill_db.yml SP=28, Cast=0, CD=0
// Code: sp_cost[1]=20 (NICHT passt: DB=28), cast_time_ms=0 (passt), delay_ms=0 (passt)
// ---------------------------------------------------------------------------
#[test]
fn al_blessing_sp_cost_matches_skill_db() {
    let skill = AlBlessing;
    assert_sp_cost(&skill, 34, 28);
}

#[test]
fn al_blessing_cast_delay_matches_skill_db() {
    let skill = AlBlessing;
    let delay = skill.calc_cast_delay(1);
    assert_eq!(
        delay.cast_time_ms, 0,
        "AL_BLESSING cast_time_ms sollte 0 sein (skill_db.yml)"
    );
    assert_eq!(
        delay.delay_ms, 0,
        "AL_BLESSING delay_ms sollte 0 sein (skill_db.yml Cooldown)"
    );
}

// ---------------------------------------------------------------------------
// AC_DOUBLE (46) — Referenz: skill_db.yml SP=0, Cast=0, CD=0
// Code: sp_cost[1]=12 (NICHT passt: DB=0), cast_time_ms=0 (passt), delay_ms=400 (NICHT passt: CD=0)
// ---------------------------------------------------------------------------
#[test]
fn ac_double_sp_cost_matches_skill_db() {
    let skill = AcDouble;
    assert_sp_cost(&skill, 46, 0);
}

#[test]
fn ac_double_cast_delay_matches_skill_db() {
    let skill = AcDouble;
    let delay = skill.calc_cast_delay(1);
    assert_eq!(
        delay.cast_time_ms, 0,
        "AC_DOUBLE cast_time_ms sollte 0 sein (skill_db.yml)"
    );
    assert_eq!(
        delay.delay_ms, 0,
        "AC_DOUBLE delay_ms sollte 0 sein (skill_db.yml Cooldown)"
    );
}

// ---------------------------------------------------------------------------
// AC_SHOWER (47) — Referenz: skill_db.yml SP=0, Cast=0, CD=0
// Code: sp_cost[1]=15 (NICHT passt: DB=0), cast_time_ms=0 (passt), delay_ms=600 (NICHT passt: CD=0)
// ---------------------------------------------------------------------------
#[test]
fn ac_shower_sp_cost_matches_skill_db() {
    let skill = AcShower;
    assert_sp_cost(&skill, 47, 0);
}

#[test]
fn ac_shower_cast_delay_matches_skill_db() {
    let skill = AcShower;
    let delay = skill.calc_cast_delay(1);
    assert_eq!(
        delay.cast_time_ms, 0,
        "AC_SHOWER cast_time_ms sollte 0 sein (skill_db.yml)"
    );
    assert_eq!(
        delay.delay_ms, 0,
        "AC_SHOWER delay_ms sollte 0 sein (skill_db.yml Cooldown)"
    );
}

// ---------------------------------------------------------------------------
// TF_STEAL (50) — Referenz: skill_db.yml SP=0, Cast=0, CD=0
// Code: sp_cost[1]=10 (NICHT passt: DB=0), cast_time_ms=500 (NICHT passt: DB=0), delay_ms=0 (passt)
// ---------------------------------------------------------------------------
#[test]
fn tf_steal_sp_cost_matches_skill_db() {
    let skill = TfSteal;
    assert_sp_cost(&skill, 50, 0);
}

#[test]
fn tf_steal_cast_delay_matches_skill_db() {
    let skill = TfSteal;
    let delay = skill.calc_cast_delay(1);
    assert_eq!(
        delay.cast_time_ms, 0,
        "TF_STEAL cast_time_ms sollte 0 sein (skill_db.yml)"
    );
    assert_eq!(
        delay.delay_ms, 0,
        "TF_STEAL delay_ms sollte 0 sein (skill_db.yml Cooldown)"
    );
}

// ---------------------------------------------------------------------------
// KN_BOWLINGBASH (62) — Referenz: skill_db.yml SP=13, Cast=0, CD=0
// Code: sp_cost[1]=15 (NICHT passt: DB=13), cast_time_ms=0 (passt), delay_ms=800 (NICHT passt: CD=0)
// ---------------------------------------------------------------------------
#[test]
fn kn_bowlingbash_sp_cost_matches_skill_db() {
    let skill = KnBowlingBash;
    assert_sp_cost(&skill, 62, 13);
}

#[test]
fn kn_bowlingbash_cast_delay_matches_skill_db() {
    let skill = KnBowlingBash;
    let delay = skill.calc_cast_delay(1);
    assert_eq!(
        delay.cast_time_ms, 0,
        "KN_BOWLINGBASH cast_time_ms sollte 0 sein (skill_db.yml)"
    );
    assert_eq!(
        delay.delay_ms, 0,
        "KN_BOWLINGBASH delay_ms sollte 0 sein (skill_db.yml Cooldown)"
    );
}

// ---------------------------------------------------------------------------
// KN_SPEARSTAB (58) — Referenz: skill_db.yml SP=0, Cast=0, CD=0
// Code: sp_cost[1]=10 (NICHT passt: DB=0), cast_time_ms=0 (passt), delay_ms=600 (NICHT passt: CD=0)
// ---------------------------------------------------------------------------
#[test]
fn kn_spearstab_sp_cost_matches_skill_db() {
    let skill = KnSpearStab;
    assert_sp_cost(&skill, 58, 0);
}

#[test]
fn kn_spearstab_cast_delay_matches_skill_db() {
    let skill = KnSpearStab;
    let delay = skill.calc_cast_delay(1);
    assert_eq!(
        delay.cast_time_ms, 0,
        "KN_SPEARSTAB cast_time_ms sollte 0 sein (skill_db.yml)"
    );
    assert_eq!(
        delay.delay_ms, 0,
        "KN_SPEARSTAB delay_ms sollte 0 sein (skill_db.yml Cooldown)"
    );
}

// ---------------------------------------------------------------------------
// CR_HOLYCROSS (253) — Referenz: skill_db.yml SP=11, Cast=0, CD=0
// Code: sp_cost[1]=25 (NICHT passt: DB=11), cast_time_ms=0 (passt), delay_ms=800 (NICHT passt: CD=0)
// ---------------------------------------------------------------------------
#[test]
fn cr_holycross_sp_cost_matches_skill_db() {
    let skill = CrHolyCross;
    assert_sp_cost(&skill, 253, 11);
}

#[test]
fn cr_holycross_cast_delay_matches_skill_db() {
    let skill = CrHolyCross;
    let delay = skill.calc_cast_delay(1);
    assert_eq!(
        delay.cast_time_ms, 0,
        "CR_HOLYCROSS cast_time_ms sollte 0 sein (skill_db.yml)"
    );
    assert_eq!(
        delay.delay_ms, 0,
        "CR_HOLYCROSS delay_ms sollte 0 sein (skill_db.yml Cooldown)"
    );
}

// ---------------------------------------------------------------------------
// CR_GRANDCROSS (254) — Referenz: skill_db.yml SP=37, Cast=0, CD=0
// Code: sp_cost[1]=60 (NICHT passt: DB=37), cast_time_ms=1000 (NICHT passt: DB=0), delay_ms=600 (NICHT passt: CD=0)
// ---------------------------------------------------------------------------
#[test]
fn cr_grandcross_sp_cost_matches_skill_db() {
    let skill = CrGrandCross;
    assert_sp_cost(&skill, 254, 37);
}

#[test]
fn cr_grandcross_cast_delay_matches_skill_db() {
    let skill = CrGrandCross;
    let delay = skill.calc_cast_delay(1);
    assert_eq!(
        delay.cast_time_ms, 0,
        "CR_GRANDCROSS cast_time_ms sollte 0 sein (skill_db.yml)"
    );
    assert_eq!(
        delay.delay_ms, 0,
        "CR_GRANDCROSS delay_ms sollte 0 sein (skill_db.yml Cooldown)"
    );
}

// ---------------------------------------------------------------------------
// MO_TRIPLEATTACK (263) — Referenz: skill_db.yml SP=0, Cast=0, CD=0
// Code: sp_cost[1]=8 (NICHT passt: DB=0), cast_time_ms=0 (passt), delay_ms=400 (NICHT passt: CD=0)
// ---------------------------------------------------------------------------
#[test]
fn mo_tripleattack_sp_cost_matches_skill_db() {
    let skill = MoTripleAttack;
    assert_sp_cost(&skill, 263, 0);
}

#[test]
fn mo_tripleattack_cast_delay_matches_skill_db() {
    let skill = MoTripleAttack;
    let delay = skill.calc_cast_delay(1);
    assert_eq!(
        delay.cast_time_ms, 0,
        "MO_TRIPLEATTACK cast_time_ms sollte 0 sein (skill_db.yml)"
    );
    assert_eq!(
        delay.delay_ms, 0,
        "MO_TRIPLEATTACK delay_ms sollte 0 sein (skill_db.yml Cooldown)"
    );
}

// ---------------------------------------------------------------------------
// MO_EXTREMITYFIST (271) — Referenz: skill_db.yml SP=0, Cast=2000, CD=0
// Code: sp_cost[1]=40 (NICHT passt: DB=0), cast_time_ms=0 (NICHT passt: DB=2000), delay_ms=1000 (NICHT passt: CD=0)
// ---------------------------------------------------------------------------
#[test]
fn mo_extremityfist_sp_cost_matches_skill_db() {
    let skill = MoExtremityFist;
    assert_sp_cost(&skill, 271, 0);
}

#[test]
fn mo_extremityfist_cast_delay_matches_skill_db() {
    let skill = MoExtremityFist;
    let delay = skill.calc_cast_delay(1);
    assert_eq!(
        delay.cast_time_ms, 2000,
        "MO_EXTREMITYFIST cast_time_ms sollte 2000 sein (skill_db.yml)"
    );
    assert_eq!(
        delay.delay_ms, 0,
        "MO_EXTREMITYFIST delay_ms sollte 0 sein (skill_db.yml Cooldown)"
    );
}

// ---------------------------------------------------------------------------
// PR_SANCTUARY (70) — Referenz: skill_db.yml SP=15, Cast=0, CD=0
// Code: sp_cost[1]=40 (NICHT passt: DB=15), cast_time_ms=1000 (NICHT passt: DB=0), delay_ms=300 (NICHT passt: CD=0)
// ---------------------------------------------------------------------------
#[test]
fn pr_sanctuary_sp_cost_matches_skill_db() {
    let skill = PrSanctuary;
    assert_sp_cost(&skill, 70, 15);
}

#[test]
fn pr_sanctuary_cast_delay_matches_skill_db() {
    let skill = PrSanctuary;
    let delay = skill.calc_cast_delay(1);
    assert_eq!(
        delay.cast_time_ms, 0,
        "PR_SANCTUARY cast_time_ms sollte 0 sein (skill_db.yml)"
    );
    assert_eq!(
        delay.delay_ms, 0,
        "PR_SANCTUARY delay_ms sollte 0 sein (skill_db.yml Cooldown)"
    );
}

// ---------------------------------------------------------------------------
// PR_TURNUNDEAD (77) — Referenz: skill_db.yml SP=0, Cast=0, CD=0
// Code: sp_cost[1]=30 (NICHT passt: DB=0), cast_time_ms=800 (NICHT passt: DB=0), delay_ms=300 (NICHT passt: CD=0)
// ---------------------------------------------------------------------------
#[test]
fn pr_turnundead_sp_cost_matches_skill_db() {
    let skill = PrTurnUndead;
    assert_sp_cost(&skill, 77, 0);
}

#[test]
fn pr_turnundead_cast_delay_matches_skill_db() {
    let skill = PrTurnUndead;
    let delay = skill.calc_cast_delay(1);
    assert_eq!(
        delay.cast_time_ms, 0,
        "PR_TURNUNDEAD cast_time_ms sollte 0 sein (skill_db.yml)"
    );
    assert_eq!(
        delay.delay_ms, 0,
        "PR_TURNUNDEAD delay_ms sollte 0 sein (skill_db.yml Cooldown)"
    );
}

// ---------------------------------------------------------------------------
// SA_LANDPROTECTOR (288) — Referenz: skill_db.yml SP=66, Cast=0, CD=0
// Code: sp_cost[1]=50 (NICHT passt: DB=66), cast_time_ms=1000 (NICHT passt: DB=0), delay_ms=300 (NICHT passt: CD=0)
// ---------------------------------------------------------------------------
#[test]
fn sa_landprotector_sp_cost_matches_skill_db() {
    let skill = SaLandProtector;
    assert_sp_cost(&skill, 288, 66);
}

#[test]
fn sa_landprotector_cast_delay_matches_skill_db() {
    let skill = SaLandProtector;
    let delay = skill.calc_cast_delay(1);
    assert_eq!(
        delay.cast_time_ms, 0,
        "SA_LANDPROTECTOR cast_time_ms sollte 0 sein (skill_db.yml)"
    );
    assert_eq!(
        delay.delay_ms, 0,
        "SA_LANDPROTECTOR delay_ms sollte 0 sein (skill_db.yml Cooldown)"
    );
}
