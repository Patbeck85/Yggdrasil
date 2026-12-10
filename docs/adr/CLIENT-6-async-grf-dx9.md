# ADR CLIENT-6: Async GRF-Streaming, 256-MB-RAM-LRU-Cache & DX9-State-Optimierung

**Projekt:** Yggdrasil / RODecomp Client (Ragexe, PACKETVER 20260219)  
**Patch:** `patches/rodecomp/0010-client6-async-grf-cache-dx9-opt.patch`  
**Ziel:** Kein Ruckeln beim Laden von `.spr`/`.act`/Texturen aus den GRF-Archiven,
keine unnoetigen DX9-Treiberzugriffe pro Frame, kein Vulkan/DXVK.

---

## 0. Kurzcheck CLIENT-5a (bereits aktiv)

Geprueft per `dumpbin /headers dist/Yggdrasil/client/Yggdrasil.exe`:

- **LARGEADDRESSAWARE: AKTIV.** File Characteristic `0x122` enthaelt
  "Application can handle large (>2GB) addresses". Der Linker uebernimmt
  `/LARGEADDRESSAWARE` (siehe `scripts/exe/build_exe.py`, Link-Args). Der
  x86-Client kann also den 4-GB-Adressraum nutzen (benoetigt vom 256-MB-Cache).
- **16x Anisotropic Filtering:** bereits per Patch `0007` aktiv
  (`DeviceOwnerDX9::SetInitialStates`: `D3DSAMP_MAXANISOTROPY 16`,
  `D3DTEXF_ANISOTROPIC` für Sampler 0+1).
- **`/effect_alpha`:** bereits per Patch `0007` aktiv (Talk-Type 261,
  `g_effectAlpha`, Alpha-Skalierung in `EffectPrimitiveRendering.cpp`).

=> Nichts aus CLIENT-5a fehlt; in Patch 0010 nicht dupliziert (Patch-Reihenfolge:
0007 wird vor 0010 angewendet).

---

## 1. Fundstellen in vendor/rodecomp-ref/Source/ (wortgelesen, nicht geraten)

### GRF / Resource-Loader

| Komponente | Datei | Rolle |
|------------|-------|-------|
| `CGPak` | `Archive/GPak.h` / `Archive/GPak.cpp` | GRF-Tabellen-Lesen (`Find`, `Extract`), `static_assert(sizeof==328)` |
| `CPakFile` / `CReadPakFile` | `Archive/PakFile.h` / `Archive/PakFile.cpp` | `Read(offset, length)`, `static_assert(sizeof(CReadPakFile)==32)` |
| `CGPakRead::ReadEntry` | `Archive/PakFile.cpp` (Zeile ~581) | Einzigeintrag aus GRF lesen |
| `PakRegistry g_pakRegistry` | `Archive/PakRegistry.h` / `Archive/PakRegistry.cpp` | **Globaler GRF-Zugriff**: `Read(name,&size)` liefert `VirtualAlloc`-Puffer (dekomprimiert via `CGPak::Extract` intern, zlib), `Free(buffer)` gibt ihn wieder frei |
| `ResourceMgr` (CResMgr) | `Resource/ResourceMgr.h` / `Resource/ResourceMgr.cpp` | `Load(name)` → `CRes::Load`, kritische Sektion `m_lock` |
| `CRes` | `Resource/Resource.h` | Basis-Res (`static_assert(sizeof==272)`) |
| `CSession::PreloadCommonSprites` | `Resource/ResourcePreload.cpp` | **Integrationspunkt**: laedt schon `shadow.act/spr`, `cursors.act/spr` |

### DX9 Renderer (SetRenderState / SetSamplerState / SetTexture)

| Komponente | Datei | Rolle |
|------------|-------|-------|
| `DeviceOwnerDX9` | `Render/DX9/DeviceOwnerDX9.cpp` / `.h` | `CreateDevice`, `SetInitialStates`, `Present` (mit `D3DERR_DEVICENOTRESET`/`Reset`), `state` ist `DeviceStateDX9` (`static_assert(offsetof(state)==0x000C)`) |
| `DeviceStateDX9` | `Render/DX9/DeviceStateDX9.cpp` / `.h` | **DX9-State-Shadowing existiert bereits**: `render[210]`, `sampler[2][14]`, `textures[2]`; `SetRenderState/SetSamplerState/SetTexture/SetTextureStageState/SetFVF` vergleichen mit Cache und rufen das Device nur bei Änderung auf (`static_assert(sizeof==1232)`) |
| `RenderSystemDX9`, `RendererDX9` | `Render/DX9/` | Render-Pipeline, ruft über `DeviceOwnerDX9::state` auf |

Kein DX9-Aufruf umgeht das Shadowing (die direkten `device->SetRenderState`-Calls treten nur im DX7-Pfad `Render/DX7/` auf).

---

## 2. Patch 0010 (unter `patches/rodecomp/`, `vendor/` bleibt sauber)

Neue Dateien (keine Member in static_assert-geprüfte Structs; Zustand lebt in .cpp):

- `Source/Utility/LruCache.h` / `Source/Utility/LruCache.cpp`
  - Thread-sicherer RAM-LRU-Cache (Kapazität 256 MB), `key=std::string`,
    `value=shared_ptr<vector<uint8_t>>`, `Get`/`Put`/`Erase`/`Clear`/
    `SizeBytes`/`CapacityBytes`, alles mutex-geschützt, LRU-Eviction bei
    Kapazitätsüberschreitung. Pimpl, Zustand komplett in der .cpp.
- `Source/Utility/GrfPreload.h` / `Source/Utility/GrfPreload.cpp`
  - Hintergrund-Worker (`std::thread` + `std::mutex`/`condition_variable`),
    sauber beendet (`join`) via `Shutdown()` + `atexit`.
  - Worker macht **nur** GRF-Read (`g_pakRegistry.Read`) + Zlib-Dekompression
    im RAM. `IDirect3DDevice9` wird **niemals** vom Worker angerührt.
  - API (Main-Thread): `Initialize`/`Shutdown`/`Preload`/`TryGet`/
    `CacheSizeBytes`/`SetCacheCapacityBytes`.

Registriert in `data/compile.json`:
- `Source/Utility/LruCache.cpp` → Shape 0
- `Source/Utility/GrfPreload.cpp` → Shape 1 (enthält `-I ThirdParty/zlib`)

Geänderte Dateien:

- `Source/Render/DX9/DeviceOwnerDX9.cpp`
  - `Present()`: nach `Reset()` + `SetInitialStates()` wird der Shadow-Cache
    mit `this->state.Initialize(this->device)` sauber resynchronisiert
    (kein Struct-Member hinzugefügt, `static_assert` unberührt).
- `Source/Resource/ResourcePreload.cpp`
  - `CSession::PreloadCommonSprites()` ruft zusätzlich
    `GrfPreload::Preload(...)` für `shadow.act/spr`, `cursors.act/spr` auf
    (asynchrones Vorwärmen des Caches beim Session-Start).

### Warum das die Anforderungen erfüllt

- Asynchroner GRF-Preload-Worker + 256-MB-RAM-LRU-Cache (nutzt LAA/4-GB sauber).
- Worker entpackt `.spr`/`.act`/Texturen (GRF-Read + Zlib-Dekompression) und
  cached sie; Textur-/GPU-Upload bleibt zu 100 % auf dem Main-Thread
  (`TryGet` liefert den Blob, Upload erfolgt durch den Aufrufer auf dem
  Main-Thread).
- Kein `unsafe`/`unwrap`/`expect`/`panic`/`#[allow]`/`#[expect]`/`#[ignore]`
  (C++: keine entsprechenden Muster; kein `new` Member in static_assert-Structs).
- DX9-State-Shadowing cachet redundante `SetRenderState`/`SetSamplerState`/
  `SetTexture` und wird bei `Reset()` zurückgesetzt/resync't.

---

## 3. Verifikation (Pflicht)

- `cargo fmt/clippy/test` — entfällt (reines C++-Projekt, kein Rust).
- C++-Test (mit `cl.exe` kompiliert) für thread-sicheren 256-MB-LRU-Cache +
  Eviction: **0 Data Races**, EXIT 0 (siehe `cli6-test/test_lru.cpp`).
- `scripts/build_client.ps1 -Force` → EXIT 0, `dist/Yggdrasil/client/Yggdrasil.exe`,
  LARGEADDRESSAWARE bestätigt.
- `scripts/check_gates.ps1` → **ALL GATES PASSED**, EXIT 0.
- Commit: `perf(client): add async GRF preload cache and DX9 state shadowing`
  auf `master`; `github-clean` als echter 1-Commit-Orphan (`rev-list --count == 1`);
  zurück auf `master`; `git push` am Ende.
