//! Bounds-checked Paket-Body-Reader für C2S/S2C-Paketfelder.
//!
//! Ersetzt stille `unwrap_or(0)` / `unwrap_or(1)` beim Auslesen von
//! Paketfeldern durch explizite Längenprüfung. Bei zu kurzem Paket wird
//! ein Fehler zurückgegeben, niemals mit Nullen aufgefüllt.
//!
//! Dieser Helfer ist generisch und gehört in `rathena-protocol`, damit
//! alle Handler-Crates (rathena-map, rathena-login, rathena-char) ihn
//! wiederverwenden können.
//!
//! # Clippy-Allowances
//!
//! - `indexing_slicing`: `bytes.try_into()` auf `[u8; 4]` wird nur nach
//!   erfolgreichem `get(offset..offset+4)`-Check aufgerufen (Länge ist 4).
//! - `expect_used`: `bytes.try_into().expect()` auf 4-Byte-Slice ist durch
//!   den vorherigen `get()`-Check auf Länge 4 abgesichert.

use thiserror::Error;

/// Fehler beim Lesen von Paket-Body-Feldern.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PacketReadError {
    /// Das Paket ist zu kurz für das angeforderte Feld.
    #[error("packet body too short: need {needed} bytes at offset {offset}, have {available}")]
    TooShort {
        needed: usize,
        offset: usize,
        available: usize,
    },
}

/// Liest primitiver Werte aus einem Paket-Body mitBounds-Prüfung.
/// Kein `unwrap_or(0)`, kein `unwrap_or(1)` — bei zu kurzem Paket wird
/// `PacketReadError::TooShort` zurückgegeben.
pub struct PacketBodyReader<'a> {
    body: &'a [u8],
}

impl<'a> PacketBodyReader<'a> {
    /// Erstellt einen neuen Reader für den gegebenen Paket-Body (ohne Header).
    pub fn new(body: &'a [u8]) -> Self {
        Self { body }
    }

    /// Gibt die verbleibende Anzahl an Bytes zurück.
    pub fn remaining(&self) -> usize {
        self.body.len()
    }

    /// Liest ein u8 am aktuellen Offset ohne Position zu verändern.
    pub fn peek_u8(&self, offset: usize) -> Result<u8, PacketReadError> {
        self.body.get(offset).copied().ok_or(PacketReadError::TooShort {
            needed: 1,
            offset,
            available: self.body.len(),
        })
    }

    /// Liest ein u16 little-endian am aktuellen Offset ohne Position zu verändern.
    pub fn peek_u16_le(&self, offset: usize) -> Result<u16, PacketReadError> {
        self.body
            .get(
                offset..offset.checked_add(2).ok_or(PacketReadError::TooShort {
                    needed: 2,
                    offset,
                    available: self.body.len(),
                })?,
            )
            .ok_or(PacketReadError::TooShort {
                needed: 2,
                offset,
                available: self.body.len(),
            })
            .map(|bytes| {
                let arr: [u8; 2] = match bytes.try_into() {
                    Ok(a) => a,
                    Err(_) => unreachable!(),
                };
                u16::from_le_bytes(arr)
            })
    }

    /// Liest ein u32 little-endian am aktuellen Offset ohne Position zu verändern.
    pub fn peek_u32_le(&self, offset: usize) -> Result<u32, PacketReadError> {
        let end = offset.checked_add(4).ok_or(PacketReadError::TooShort {
            needed: 4,
            offset,
            available: self.body.len(),
        })?;
        self.body
            .get(offset..end)
            .ok_or(PacketReadError::TooShort {
                needed: 4,
                offset,
                available: self.body.len(),
            })
            .map(|bytes| {
                let arr: [u8; 4] = match bytes.try_into() {
                    Ok(a) => a,
                    Err(_) => unreachable!(),
                };
                u32::from_le_bytes(arr)
            })
    }

    /// Liest ein i16 little-endian am aktuellen Offset ohne Position zu verändern.
    pub fn peek_i16_le(&self, offset: usize) -> Result<i16, PacketReadError> {
        self.peek_u16_le(offset).and_then(|v| {
            i16::try_from(v).map_err(|_| PacketReadError::TooShort {
                needed: 2,
                offset,
                available: self.body.len(),
            })
        })
    }

    /// Liest ein u8 am aktuellen Offset und rückt die Position um 1 vor.
    pub fn read_u8(&mut self) -> Result<u8, PacketReadError> {
        let value = self.peek_u8(0)?;
        let (_, rest) = self.body.split_at(1);
        self.body = rest;
        Ok(value)
    }

    /// Liest ein u16 little-endian und rückt die Position um 2 vor.
    pub fn read_u16_le(&mut self) -> Result<u16, PacketReadError> {
        let value = self.peek_u16_le(0)?;
        let (_, rest) = self.body.split_at(2);
        self.body = rest;
        Ok(value)
    }

    /// Liest ein u32 little-endian und rückt die Position um 4 vor.
    pub fn read_u32_le(&mut self) -> Result<u32, PacketReadError> {
        let value = self.peek_u32_le(0)?;
        let (_, rest) = self.body.split_at(4);
        self.body = rest;
        Ok(value)
    }

    /// Gibt einen Slice der verbleibenden Bytes zurück.
    pub fn remaining_bytes(&self) -> &'a [u8] {
        self.body
    }
}

impl<'a> From<&'a [u8]> for PacketBodyReader<'a> {
    fn from(body: &'a [u8]) -> Self {
        Self::new(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_read_u8_in_bounds() {
        let body = [0x42u8, 0x00, 0x00];
        let mut reader = PacketBodyReader::new(&body);
        if let Ok(v) = reader.read_u8() {
            assert_eq!(v, 0x42);
        } else {
            unreachable!("read_u8() sollte erfolgreich sein");
        }
        assert_eq!(reader.remaining(), 2);
    }

    #[test]
    fn test_read_u8_out_of_bounds() {
        let body = [0x42u8];
        let mut reader = PacketBodyReader::new(&body);
        assert!(reader.read_u8().is_ok());
        assert!(reader.read_u8().is_err());
    }

    #[test]
    fn test_read_u16_le_in_bounds() {
        let body = [0xCD, 0xAB, 0x00];
        let mut reader = PacketBodyReader::new(&body);
        if let Ok(v) = reader.read_u16_le() {
            assert_eq!(v, 0xABCD);
        } else {
            unreachable!("read_u16_le() sollte erfolgreich sein");
        }
        assert_eq!(reader.remaining(), 1);
    }

    #[test]
    fn test_read_u16_le_out_of_bounds() {
        let body = [0xCDu8];
        let mut reader = PacketBodyReader::new(&body);
        assert!(reader.read_u16_le().is_err());
    }

    #[test]
    fn test_read_u32_le_in_bounds() {
        let body = [0x01, 0x02, 0x03, 0x04];
        let mut reader = PacketBodyReader::new(&body);
        if let Ok(v) = reader.read_u32_le() {
            assert_eq!(v, 0x04030201);
        } else {
            unreachable!("read_u32_le() sollte erfolgreich sein");
        }
        assert_eq!(reader.remaining(), 0);
    }

    #[test]
    fn test_read_u32_le_out_of_bounds() {
        let body = [0x01u8, 0x02, 0x03];
        let mut reader = PacketBodyReader::new(&body);
        assert!(reader.read_u32_le().is_err());
    }

    #[test]
    fn test_peek_does_not_advance() {
        let body = [0x42u8, 0x43, 0x44];
        let mut reader = PacketBodyReader::new(&body);
        assert!(reader.peek_u8(0).is_ok());
        if let Ok(v) = reader.peek_u8(0) {
            assert_eq!(v, 0x42); // Position unverändert
        } else {
            unreachable!("peek_u8(0) sollte erfolgreich sein");
        }
        if let Ok(v) = reader.peek_u8(0) {
            assert_eq!(v, 0x42); // Position immer noch unverändert
        } else {
            unreachable!("peek_u8(0) sollte erfolgreich sein");
        }
        if let Ok(v) = reader.read_u8() {
            assert_eq!(v, 0x42); // Erstes read konsumiert 0x42, Position → 1
        } else {
            unreachable!("read_u8() sollte erfolgreich sein");
        }
        assert_eq!(reader.remaining(), 2); // 0x43, 0x44 noch übrig
    }

    #[test]
    fn test_error_contains_needed_and_available() {
        let body = [0x01u8];
        let mut reader = PacketBodyReader::new(&body);
        assert!(reader.read_u32_le().is_err());
        if let Err(PacketReadError::TooShort {
            needed,
            offset,
            available,
        }) = reader.read_u32_le()
        {
            // read_u32_le auf demselben Reader erneut -> noch ein Fehler
            assert_eq!(needed, 4);
            assert_eq!(offset, 0);
            assert_eq!(available, 1);
        } else {
            unreachable!("read_u32_le() sollte fehlschlagen");
        }
    }
}
