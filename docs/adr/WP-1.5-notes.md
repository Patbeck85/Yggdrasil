# ADR-WP-1.5: Legacy & Modern Crypto

## Status
Accepted

## Context
Work Package 1.5 implements cryptographic primitives required for rAthena compatibility:
- MD5-based authentication hash (RO client login protocol compatible)
- Argon2id password hashing for secure credential storage
- Blowfish-CBC encryption for GRF file handling

## Decision
Implemented a `crypto` module in `rathena-common` with three submodules:

### `auth_hash` — RO Client Authentication
- `md5_digest` / `md5_hex`: Standard MD5 via `md5` crate (v0.8)
- `compute_auth_hash(username, password, salt)`: Computes MD5(username + password + salt) as hex string, matching rAthena's `make_hash` / `MD5_crypt`
- `verify_md5_hex`: Constant-time comparison to prevent timing attacks
- Uses `md5::compute` for simplicity and correctness

### `password` — Argon2id Password Hashing
- `hash_password(password, config)`: Returns PHC-format string with embedded salt and parameters
- `verify_password(password, hash)`: Verifies against stored PHC hash
- Configurable via `CryptoConfig` (memory_cost=65536 KiB, time_cost=3, parallelism=4)
- Uses `argon2` crate v0.5 with `Algorithm::Argon2id`, `Version::V0x13`

### `grf_crypto` — Blowfish-CBC for GRF Files
- `encrypt(key, iv, plaintext)` / `decrypt(key, iv, ciphertext)`: CBC mode with PKCS7 padding
- Block size: 8 bytes, max key length: 56 bytes
- Uses `blowfish` crate v0.10 with `cipher` traits (`BlockCipherEncrypt`, `BlockCipherDecrypt`)
- Big-endian byte order (`BigEndian`) for rAthena compatibility
- `Array::from_mut_slice` (deprecated but only working API) with `#[allow(deprecated)]`

## Security Considerations
- No `panic!`, `unwrap()`, `expect()` in production code — all errors returned as `CryptoError`
- Constant-time MD5 comparison prevents timing attacks
- Argon2id parameters exceed minimum requirements (memory ≥ 256 KiB for Argon2id)
- Blowfish key validation (1-56 bytes)
- PKCS7 padding validation on decrypt prevents padding oracle attacks

## Compliance
- Zero `unsafe_code`
- All public items documented
- Clippy clean (`-D warnings`)
- Enterprise rules followed (wrapping arithmetic, no indexing panics, iterators over indices)

## Consequences
- New dependencies: `md5`, `argon2`, `blowfish`, `cipher`, `byteorder`
- `rathena-common` now provides complete crypto foundation for login, char, and map servers
- GRF encryption/decryption ready for `rathena-tools` integration

## References
- rAthena source: `src/common/crypt.{hpp,cpp}`
- rAthena source: `src/login/login.c` (auth hash)
- Argon2 RFC 9106
- Blowfish specification (Schneier)