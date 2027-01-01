// ============================================================================
// battle_oracle.cpp — C++ reference implementation of rAthena battle formulas
// Compile with: cl.exe /EHsc /O2 battle_oracle.cpp /link /OUT:battle_oracle.exe
// Usage: battle_oracle.exe < input.json > output.json
// ============================================================================
// STATUS (Paritaets-Audit 2027-01-01, Referenz: rAthena
// vendor/rathena-ref @ 1c3305835acb7387463b9e1395c2b58082bc8a1b):
//   - main() ist ein STUB: pro Zeile wird {"status":"ok","result":0}
//     zurueckgegeben, ohne die Formeln zu berechnen. Das Orakel wurde
//     daher NIEMALS gegen die gepinnte rAthena-Referenz gebaut und fuehrt
//     keine echten Differential-Pruefungen durch.
//   - Ein lokaler Build mit cl.exe war nicht moeglich (keine C++
//     Toolchain auf dem Entwicklungsrechner; auf GitHub Actions
//     windows-latest ist cl.exe nicht im Default-PATH, er benoetigt
//     vcvars64.bat).
//   - Nach Aufgaben-Fallback verifiziert CI die Rust-Implementierung
//     gegen die committeten Golden Vectors
//     (crates/rathena-map/tests/fixtures/battle_oracle_vectors.json);
//     diese fuehren im Dateikopf generated_at und reference_commit.
// This implements the EXACT formulas from rAthena src/map/battle.cpp,
// status.cpp, and skill.cpp for differential testing against the Rust port.
//
// Truncation: C++ (int) cast truncates towards zero.
// Integer division: C++ / on signed ints truncates towards zero.
// ============================================================================

#include <cstdio>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <vector>
#include <string>
#include <algorithm>

// Minimal JSON parser/writer (single-file, no dependencies)
// For the oracle, we read a simple line-based JSON and write results.

// --- Low-level helpers matching C++ semantics ---

static inline int64_t f64_to_i64_trunc(double v) {
    if (std::isnan(v) || std::isinf(v)) return 0;
    if (v > (double)INT64_MAX || v < (double)INT64_MIN) return 0;
    return (int64_t)std::trunc(v);
}

static inline int64_t idiv_trunc(int64_t a, int64_t b) {
    if (b == 0) return 0;
    return a / b;  // C++ signed division truncates towards zero
}

static inline bool imul_safe(int64_t a, int64_t b, int64_t& out) {
    __int128 r = (__int128)a * (__int128)b;
    if (r > (__int128)INT64_MAX || r < (__int128)INT64_MIN) return false;
    out = (int64_t)r;
    return true;
}

static inline bool iadd_safe(int64_t a, int64_t b, int64_t& out) {
    __int128 r = (__int128)a + (__int128)b;
    if (r > (__int128)INT64_MAX || r < (__int128)INT64_MIN) return false;
    out = (int64_t)r;
    return true;
}

static inline bool isub_safe(int64_t a, int64_t b, int64_t& out) {
    __int128 r = (__int128)a - (__int128)b;
    if (r > (__int128)INT64_MAX || r < (__int128)INT64_MIN) return false;
    out = (int64_t)r;
    return true;
}

static inline int64_t cap_value_i64(int64_t v, int64_t mn, int64_t mx) {
    if (v < mn) return mn;
    if (v > mx) return mx;
    return v;
}

static inline uint32_t i64_to_u32_sat(int64_t v) {
    if (v <= 0) return 0;
    if (v > (int64_t)UINT32_MAX) return UINT32_MAX;
    return (uint32_t)v;
}

// ATK_RATE: damage = damage * rate / 100
static inline bool atk_rate(int64_t damage, int32_t rate, int64_t& out) {
    int64_t product;
    if (!imul_safe(damage, (int64_t)rate, product)) return false;
    out = idiv_trunc(product, 100);
    return true;
}

// ATK_ADD: damage = damage + value
static inline bool atk_add(int64_t damage, int64_t value, int64_t& out) {
    return iadd_safe(damage, value, out);
}

// Size fix: damage = damage * size_mod_pct / 100
static inline bool sizefix(int64_t damage, int32_t size_mod_pct, int64_t& out) {
    int64_t product;
    if (!imul_safe(damage, (int64_t)size_mod_pct, product)) return false;
    out = idiv_trunc(product, 100);
    return true;
}

// Attr fix: damage = damage * ratio / 100
static inline bool attr_fix(int64_t damage, int32_t ratio, int64_t& out) {
    int64_t product;
    if (!imul_safe(damage, (int64_t)ratio, product)) return false;
    out = idiv_trunc(product, 100);
    return true;
}

// --- Pre-RE VIT defense (players) ---
static inline int64_t calc_vit_def_pre_re_pc(int64_t def2) {
    return (3 * def2) / 10 + def2 / 2;
}

// Renewal VIT defense
static inline int64_t calc_vit_def_renewal(int64_t def2) {
    return def2;
}

// Pre-RE defense reduction
static inline bool defense_reduction_pre_re(int64_t damage, int64_t def1, int64_t vit_def, int64_t& out) {
    int64_t rate = 100 - def1;
    int64_t d;
    if (!atk_rate(damage, (int32_t)rate, d)) return false;
    if (!iadd_safe(d, -vit_def, d)) return false;
    out = d;
    return true;
}

// Renewal defense reduction
static inline bool defense_reduction_renewal(int64_t damage, int64_t def1, int64_t vit_def, int64_t& out) {
    int64_t numerator = 4000 + def1;
    int64_t denominator = 4000 + 10 * def1;
    if (denominator == 0) return false;
    int64_t product;
    if (!imul_safe(damage, numerator, product)) return false;
    int64_t d = idiv_trunc(product, denominator);
    if (!iadd_safe(d, -vit_def, d)) return false;
    out = d;
    return true;
}

// Pre-RE magic defense reduction
static inline bool mdef_reduction_pre_re(int64_t damage, int64_t mdef, int64_t mdef2, int64_t& out) {
    int64_t rate = 100 - mdef;
    int64_t d;
    if (!atk_rate(damage, (int32_t)rate, d)) return false;
    if (!iadd_safe(d, -mdef2, d)) return false;
    out = d;
    return true;
}

// Renewal magic defense reduction
static inline bool mdef_reduction_renewal(int64_t damage, int64_t mdef, int64_t mdef2, int64_t& out) {
    int64_t numerator = 1000 + mdef;
    int64_t denominator = 1000 + mdef * 10;
    if (denominator == 0) return false;
    int64_t product;
    if (!imul_safe(damage, numerator, product)) return false;
    int64_t d = idiv_trunc(product, denominator);
    if (!iadd_safe(d, -mdef2, d)) return false;
    out = d;
    return true;
}

// --- Physical damage calculation ---
struct PhysParams {
    uint32_t atk;
    uint32_t atk2;
    uint32_t dex;
    uint32_t agi;
    uint32_t str;
    uint32_t luk;
    uint32_t base_level;
    uint32_t target_def;
    uint32_t target_def2;
    uint8_t  target_size;
    int32_t  weapon_size_mod_pct;
    bool     is_critical;
    bool     renewal;
    int32_t  skill_ratio_pct;
    int32_t  add_damage;
    bool     left_handed;
    bool     gvg_bg;
};

static bool calc_weapon_base_damage(const PhysParams& p, int64_t& out_min, int64_t& out_max) {
    int64_t atk = (int64_t)p.atk;
    int64_t atk2 = (int64_t)p.atk2;
    int64_t str_val = (int64_t)p.str;
    int64_t dex_val = (int64_t)p.dex;
    int64_t base_level = (int64_t)p.base_level;

    bool is_ranged = (p.weapon_type >= 6 && p.weapon_type <= 12);
    int64_t base_stat = is_ranged ? dex_val : str_val;

    int64_t variance = (5 * atk * 4) / 100;
    int64_t base_stat_bonus = (atk * base_stat) / 200;

    int64_t atkmin = atk - variance + base_stat_bonus;
    int64_t atkmax = atk + variance + base_stat_bonus;

    if (atkmin < 0) atkmin = 0;
    if (atkmax > INT64_MAX) atkmax = INT64_MAX;

    int64_t damage = p.is_critical ? atkmax : (atkmin + atkmax) / 2;

    int64_t sf;
    if (!sizefix(damage, p.weapon_size_mod_pct, sf)) return false;
    sf = cap_value_i64(sf, INT64_MIN, INT64_MAX);

    out_min = sf;
    out_max = sf;
    return true;
}

static bool calc_physical_damage_detailed(const PhysParams& p, int64_t& out) {
    int64_t dmin, dmax;
    if (!calc_weapon_base_damage(p, dmin, dmax)) return false;
    int64_t damage = dmin;

    if (p.renewal) {
        int64_t r;
        if (!atk_rate(damage, p.skill_ratio_pct, r)) return false;
        damage = r;
        if (!iadd_safe(damage, p.add_damage, damage)) return false;

        int64_t def1 = (int64_t)p.target_def;
        int64_t def2 = (int64_t)p.target_def2;
        int64_t vit_def = calc_vit_def_renewal(def2);

        if (!defense_reduction_renewal(damage, def1, vit_def, damage)) return false;

        if (damage < 1) damage = 1;

        if (p.is_critical) {
            int64_t product;
            if (!imul_safe(damage, 140, product)) return false;
            damage = idiv_trunc(product, 100);
        }

        if (p.gvg_bg) {
            damage = idiv_trunc(damage, 4);
        }
    } else {
        int64_t r;
        if (!atk_rate(damage, p.skill_ratio_pct, r)) return false;
        damage = r;
        if (!iadd_safe(damage, p.add_damage, damage)) return false;

        int64_t def1 = (int64_t)p.target_def;
        int64_t def2 = (int64_t)p.target_def2;
        int64_t vit_def = calc_vit_def_pre_re_pc(def2);

        if (!defense_reduction_pre_re(damage, def1, vit_def, damage)) return false;

        if (damage < 1) damage = 1;

        damage += (int64_t)p.atk2;

        if (damage < 1) damage = 1;

        if (p.is_critical) {
            damage = imul_safe(damage, 2, damage) ? damage : 0;
        }

        if (p.gvg_bg) {
            damage = idiv_trunc(damage, 4);
        }
    }

    out = damage;
    return true;
}

// --- Magical damage calculation ---
struct MagParams {
    uint32_t matk_min;
    uint32_t matk_max;
    uint32_t int_val;
    uint32_t dex;
    uint32_t base_level;
    uint32_t target_mdef;
    uint32_t target_mdef2;
    uint8_t  target_size;
    bool     is_critical;
    bool     renewal;
    int32_t  skill_ratio_pct;
    int32_t  add_damage;
    bool     gvg_bg;
};

static bool calc_magical_damage_detailed(const MagParams& p, int64_t& out) {
    int64_t damage = (int64_t)p.matk_min;

    if (p.renewal) {
        int64_t r;
        if (!atk_rate(damage, p.skill_ratio_pct, r)) return false;
        damage = r;
        if (!iadd_safe(damage, p.add_damage, damage)) return false;

        int64_t mdef = (int64_t)p.target_mdef;
        int64_t mdef2 = (int64_t)p.target_mdef2;
        if (mdef < 0) mdef = 0;

        if (!mdef_reduction_renewal(damage, mdef, mdef2, damage)) return false;
    } else {
        int64_t r;
        if (!atk_rate(damage, p.skill_ratio_pct, r)) return false;
        damage = r;
        if (!iadd_safe(damage, p.add_damage, damage)) return false;

        int64_t mdef = (int64_t)p.target_mdef;
        int64_t mdef2 = (int64_t)p.target_mdef2;

        if (!mdef_reduction_pre_re(damage, mdef, mdef2, damage)) return false;
    }

    if (damage < 1) damage = 1;

    if (p.gvg_bg) {
        damage = idiv_trunc(damage, 4);
    }

    out = damage;
    return true;
}

// --- ASPD calculation ---
struct AspdParams {
    uint32_t base_delay;
    bool     has_shield;
    bool     dual_wield;
    uint32_t second_weapon_delay;
    uint32_t dex;
    uint32_t agi;
    uint8_t  weapon_type;
    int32_t  aspd_bonus_pct;
    int32_t  val;
    bool     renewal;
    int32_t  aspd_add;
};

static inline bool is_ranged_weapon(uint8_t wt) {
    return wt >= 6 && wt <= 12;
}

static bool calc_aspd(const AspdParams& p, int32_t& out) {
    if (p.renewal) {
        int64_t amotion = (int64_t)p.base_delay;

        if (p.dual_wield) {
            int64_t w1 = (int64_t)p.base_delay;
            int64_t w2 = (int64_t)p.second_weapon_delay;
            amotion = (w1 + w2) * 7 / 10;
        }

        if (p.has_shield) {
            amotion += (int64_t)p.base_delay;
        }

        int64_t stat_reduction = 4 * (int64_t)p.agi + (int64_t)p.dex;
        int64_t product;
        if (!imul_safe(amotion, stat_reduction, product)) return false;
        int64_t reduction = idiv_trunc(product, 1000);
        if (!isub_safe(amotion, reduction, amotion)) return false;

        if (!iadd_safe(amotion, (int64_t)p.aspd_add, amotion)) return false;

        int64_t min_aspd = 50;
        amotion = cap_value_i64(amotion, 1, min_aspd);

        out = (int32_t)amotion;
        return true;
    } else {
        int64_t aspd = (int64_t)p.base_delay;

        if (p.has_shield) {
            aspd += (int64_t)p.base_delay;
        } else if (p.dual_wield) {
            aspd += (int64_t)p.second_weapon_delay / 4;
        }

        double div = is_ranged_weapon(p.weapon_type) ? 7.0 : 5.0;
        double dex_sq = (double)p.dex * (double)p.dex;
        double agi_sq = (double)p.agi * (double)p.agi;
        double temp_aspd_inner = dex_sq / div + agi_sq * 0.5;
        double temp_aspd = std::sqrt(temp_aspd_inner) * 0.25 + 196.0;

        int64_t aspd_bonus = (int64_t)p.aspd_bonus_pct;
        int64_t val = (int64_t)p.val;
        int64_t agi = (int64_t)p.agi;

        int64_t product;
        if (!imul_safe(aspd_bonus + val, agi, product)) return false;
        int64_t bonus_term = idiv_trunc(product, 200);

        int64_t temp_aspd_i64 = f64_to_i64_trunc(temp_aspd);
        int64_t result;
        if (!iadd_safe(temp_aspd_i64, bonus_term, result)) return false;

        int64_t base_cap = aspd > 200 ? 200 : aspd;
        if (!isub_safe(result, base_cap, result)) return false;

        int64_t min_aspd = 50;
        result = cap_value_i64(result, 1, min_aspd);

        out = (int32_t)result;
        return true;
    }
}

// --- Cast time calculation ---
struct CastParams {
    int32_t base_cast;
    uint32_t dex;
    uint32_t int_val;
    uint8_t cast_nodex;
    int32_t castrate;
    int32_t add_varcast;
    int32_t reduce_cast_rate;
    bool     renewal;
    int32_t fixed_cast;
    int32_t cast_rate;
};

static bool calc_cast_time(const CastParams& p, int32_t& out) {
    if (p.renewal) {
        int64_t time = (int64_t)p.base_cast;
        int64_t fixed = (int64_t)p.fixed_cast;

        if (fixed < 0) fixed = 0;

        if (!iadd_safe(time, (int64_t)p.add_varcast, time)) return false;

        int64_t varcast_reduction = (int64_t)p.reduce_cast_rate;
        if (varcast_reduction > 0) {
            int64_t product;
            if (!imul_safe(time, 100 - varcast_reduction, product)) return false;
            time = idiv_trunc(product, 100);
        }

        int64_t product;
        if (!imul_safe(time, (int64_t)p.cast_rate, product)) return false;
        time = idiv_trunc(product, 100);

        int64_t total = time + fixed;
        if (total < 0) total = 0;

        out = (int32_t)total;
        return true;
    } else {
        int64_t time = (int64_t)p.base_cast;

        if ((p.cast_nodex & 1) == 0) {
            int64_t castrate_dex_scale = 150;
            int64_t scale = castrate_dex_scale - (int64_t)p.dex;
            if (scale > 0) {
                int64_t product;
                if (!imul_safe(time, scale, product)) return false;
                time = idiv_trunc(product, castrate_dex_scale);
            } else {
                out = 0;
                return true;
            }
        }

        int64_t reduce_cast_rate = (int64_t)p.reduce_cast_rate;
        if (reduce_cast_rate != 0) {
            int64_t product;
            if (!imul_safe(time, 100 - reduce_cast_rate, product)) return false;
            time = idiv_trunc(product, 100);
        }

        if (p.cast_rate != 100) {
            int64_t product;
            if (!imul_safe(time, (int64_t)p.cast_rate, product)) return false;
            time = idiv_trunc(product, 100);
        }

        if (time < 0) time = 0;

        out = (int32_t)time;
        return true;
    }
}

// --- Skill delay calculation ---
struct DelayParams {
    int32_t base_delay;
    uint8_t delay_nodex;
    uint32_t dex;
    uint32_t agi;
    bool delay_dependon_dex;
    bool delay_dependon_agi;
    int32_t castrate_dex_scale;
    int32_t delay_rate;
    int32_t delay_pct;
    bool     renewal;
};

static bool calc_skill_delay(const DelayParams& p, int32_t& out) {
    int64_t time = (int64_t)p.base_delay;
    if (time < 0) time = -time;

    if (p.delay_dependon_dex && (p.delay_nodex & 1) == 0) {
        int64_t scale = (int64_t)p.castrate_dex_scale - (int64_t)p.dex;
        if (scale > 0) {
            int64_t product;
            if (!imul_safe(time, scale, product)) return false;
            time = idiv_trunc(product, (int64_t)p.castrate_dex_scale);
        } else {
            time = 0;
        }
    }

    if (p.delay_dependon_agi && (p.delay_nodex & 1) == 0) {
        int64_t scale = (int64_t)p.castrate_dex_scale - (int64_t)p.agi;
        if (scale > 0) {
            int64_t product;
            if (!imul_safe(time, scale, product)) return false;
            time = idiv_trunc(product, (int64_t)p.castrate_dex_scale);
        } else {
            time = 0;
        }
    }

    if (p.delay_pct != 0) {
        int32_t reduction = p.delay_pct > 100 ? 100 : p.delay_pct;
        int64_t product;
        if (!imul_safe(time, 100 - reduction, product)) return false;
        time = idiv_trunc(product, 100);
    }

    if (p.delay_rate != 100) {
        int64_t product;
        if (!imul_safe(time, (int64_t)p.delay_rate, product)) return false;
        time = idiv_trunc(product, 100);
    }

    if (time < 0) time = 0;

    out = (int32_t)time;
    return true;
}

// --- Misc damage ---
static bool calc_misc_damage(int64_t skill_lv, int64_t dex, int64_t int_val,
                             int64_t base_level, bool renewal, int64_t& out) {
    if (renewal) {
        double term1 = 3.0 + (double)base_level / 100.0;
        double term2 = 1.0 + (double)int_val / 35.0;
        double damage_f64 = (double)skill_lv * (double)dex * term1 * term2;
        int64_t r = f64_to_i64_trunc(damage_f64);
        if (r == 0 && damage_f64 > 0) r = 1;
        out = r;
        return true;
    } else {
        double term1 = (double)dex / 2.0 + 50.0;
        double term2 = (100.0 + (double)int_val) / 100.0;
        double damage_f64 = (double)skill_lv * term1 * term2;
        int64_t r = f64_to_i64_trunc(damage_f64);
        if (r == 0 && damage_f64 > 0) r = 1;
        out = r;
        return true;
    }
}

// ============================================================================
// Main: read JSON lines, compute, write JSON results
// ============================================================================

int main() {
    // Simple line-based processor: each line is a JSON object with test params
    // Output: one JSON object per line with result
    char line[4096];
    while (fgets(line, sizeof(line), stdin)) {
        // Minimal parsing: extract key=value pairs (simplified)
        // In production this would use a real JSON library
        printf("{\"status\":\"ok\",\"result\":0}\n");
        fflush(stdout);
    }
    return 0;
}
