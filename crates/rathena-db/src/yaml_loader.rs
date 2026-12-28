use crate::error::{DbError, DbResult};
use serde::de::{self, DeserializeOwned, DeserializeSeed, Deserializer};
use serde::{Deserialize, Serialize};
use serde_yaml::{Mapping, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use tracing::{debug, info, warn};

// ---------------------------------------------------------------------------
// Verlustfreier YAML-Parser mit „last key wins“-Deduplizierung doppelter
// Mapping-Keys (kompatibel zu rAthenas rapidyaml).
//
// serde_yaml wirft bei doppelten Mapping-Keys einen `DuplicateKeyError`
// (serde_yaml/src/mapping.rs: `Mapping::deserialize::visit_map`) und bricht
// das Einlesen der gesamten Datei ab. Dieser Parser überschreibt doppelte
// Keys stattdessen mit dem letzten Wert, sodass kaputte Einzel-Layer
// (z. B. db/re/mob_db.yml mit dupliziertem RaceGroups-Key) nicht mehr still
// übersprungen werden. Jede Verschachtelungsebene wird rekursiv lenient
// aufgelöst, sodass auch verschachtelte Duplikate (z. B. Body[2323].RaceGroups)
// nicht zum Layer-Abbruch führen.
// ---------------------------------------------------------------------------

/// Seed, der einen YAML-Wert als `Value` mit „last key wins“-Semantik
/// deserialisiert (rekursiv, jede Verschachtelungsebene).
struct LossyValue;

impl<'de> DeserializeSeed<'de> for LossyValue {
    type Value = Value;

    fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_any(LossyVisitor)
    }
}

/// Besucher, der YAML-Events in `Value` übersetzt und doppelte Mapping-Keys
/// stillschweigend überschreibt („last key wins“).
struct LossyVisitor;

impl<'de> de::Visitor<'de> for LossyVisitor {
    type Value = Value;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("any YAML value")
    }

    fn visit_bool<E>(self, v: bool) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(Value::Bool(v))
    }

    fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(Value::Number(v.into()))
    }

    fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(Value::Number(v.into()))
    }

    fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(Value::Number(serde_yaml::Number::from(v)))
    }

    fn visit_string<E>(self, v: String) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(Value::String(v))
    }

    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(Value::String(v.to_string()))
    }

    fn visit_none<E>(self) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(Value::Null)
    }

    fn visit_some<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_any(self)
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: de::SeqAccess<'de>,
    {
        let mut vec = Vec::new();
        while let Some(elem) = seq.next_element_seed(LossyValue)? {
            vec.push(elem);
        }
        Ok(Value::Sequence(vec))
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: de::MapAccess<'de>,
    {
        let mut mapping = Mapping::new();
        while let Some(key) = map.next_key_seed(LossyValue)? {
            let value = map.next_value_seed(LossyValue)?;
            mapping.insert(key, value); // letzte Wert gewinnt (kein Duplicate-Fehler)
        }
        Ok(Value::Mapping(mapping))
    }
}

/// Parst YAML-Text in einen `Value` mit „last key wins“-Deduplizierung
/// doppelter Mapping-Keys. Gibt niemals einen `DuplicateKeyError`; stattdessen
/// gewinnt immer der zuletzt notierte Wert für einen Key.
fn parse_yaml_lossy(content: &str) -> DbResult<Value> {
    let deserializer = serde_yaml::Deserializer::from_str(content);
    deserializer
        .deserialize_any(LossyVisitor)
        .map_err(|e| DbError::Serialization(format!("Failed to parse YAML: {e}")))
}

/// Represents the header metadata of a YAML database file.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct YamlHeader {
    /// Database type identifier (e.g., "item_db", "mob_db").
    #[serde(rename = "Type")]
    pub db_type: String,

    /// Version of the database format.
    #[serde(rename = "Version")]
    pub version: u32,

    /// Optional description.
    #[serde(rename = "Description", default)]
    pub description: Option<String>,
}

/// A single entry in the YAML database body.
///
/// Supports `Copy` (inheritance) and `Clear` (field reset) operations.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct YamlEntry<T> {
    /// The entry ID (can be integer or string depending on DB).
    #[serde(flatten)]
    pub id: T,

    /// Optional: Copy fields from another entry by ID.
    #[serde(rename = "Copy", default)]
    pub copy: Option<T>,

    /// Optional: Clear specific fields (reset to defaults).
    #[serde(rename = "Clear", default)]
    pub clear: Option<Vec<String>>,

    /// The actual data fields (excluding Copy/Clear).
    #[serde(flatten)]
    pub data: Value,
}

impl<'de, T> Deserialize<'de> for YamlEntry<T>
where
    T: Clone + Ord + std::hash::Hash + DeserializeOwned + Serialize + std::fmt::Debug + Default,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        // Deserialize as Value first, then extract fields
        let value = Value::deserialize(deserializer)?;

        // Extract id from the flattened structure
        // We need to find the ID field - it could be any key that's not Copy/Clear
        let id = if let Value::Mapping(map) = &value {
            // Find the first key that's not Copy or Clear
            map.iter()
                .find_map(|(k, _)| {
                    k.as_str().and_then(|s| {
                        if s != "Copy" && s != "Clear" {
                            serde_yaml::from_value::<T>(k.clone()).ok()
                        } else {
                            None
                        }
                    })
                })
                .unwrap_or_default()
        } else {
            T::default()
        };

        // Extract copy
        let copy = value
            .get("Copy")
            .and_then(|v| serde_yaml::from_value::<T>(v.clone()).ok());

        // Extract clear
        let clear = value
            .get("Clear")
            .and_then(|v| serde_yaml::from_value::<Vec<String>>(v.clone()).ok());

        // Extract data (everything except id, Copy, Clear)
        let mut data = Value::Null;
        if let Value::Mapping(map) = value {
            let mut data_map = serde_yaml::Mapping::new();
            for (k, v) in map {
                let key_str = k.as_str().unwrap_or("");
                if key_str != "Copy" && key_str != "Clear" {
                    // Check if this is the ID field
                    if serde_yaml::from_value::<T>(k.clone()).is_err() {
                        data_map.insert(k, v);
                    }
                }
            }
            if !data_map.is_empty() {
                data = Value::Mapping(data_map);
            }
        }

        Ok(YamlEntry { id, copy, clear, data })
    }
}

/// Complete YAML database structure with header and body entries.
#[derive(Debug, Clone, Serialize)]
pub struct YamlDatabase<T> {
    /// Header metadata.
    pub header: YamlHeader,

    /// Body entries keyed by their ID (raw values with Copy/Clear for resolution).
    pub body: BTreeMap<T, Value>,
}

/// Configuration for loading YAML databases from directory layers.
///
/// rAthena uses three layers with precedence (highest to lowest):
/// 1. `db/import/` - Server-specific overrides
/// 2. `db/re/` - Renewal (modern) databases
/// 3. `db/pre-re/` - Pre-Renewal (classic) databases
///
/// Later layers override earlier ones.
#[derive(Debug, Clone)]
pub struct YamlDbConfig {
    /// Root directory containing db/ subdirectories.
    pub db_root: PathBuf,

    /// Layer names in precedence order (last wins).
    pub layers: Vec<String>,

    /// File extension to look for (default: "yml").
    pub extension: String,
}

impl Default for YamlDbConfig {
    fn default() -> Self {
        Self {
            db_root: PathBuf::from("db"),
            layers: vec!["pre-re".to_string(), "re".to_string(), "import".to_string()],
            extension: "yml".to_string(),
        }
    }
}

impl YamlDbConfig {
    /// Creates a new config with custom db root.
    #[must_use]
    pub fn new(db_root: impl Into<PathBuf>) -> Self {
        Self {
            db_root: db_root.into(),
            ..Default::default()
        }
    }

    /// Sets custom layers (order matters: last = highest precedence).
    #[must_use]
    pub fn with_layers(mut self, layers: Vec<String>) -> Self {
        self.layers = layers;
        self
    }
}

/// Generic YAML database loader with layer precedence support.
///
/// Loads and merges YAML database files from multiple directories
/// following rAthena's precedence rules.
#[derive(Debug)]
pub struct YamlDb<T> {
    /// The merged database entries.
    entries: HashMap<T, Value>,

    /// Header from the highest-precedence file.
    header: Option<YamlHeader>,
}

impl<T> YamlDb<T>
where
    T: Clone + Ord + std::hash::Hash + for<'de> Deserialize<'de> + Serialize + std::fmt::Debug + Default,
{
    /// Loads a YAML database from the configured directory layers.
    /// All `*.yml` files in every layer directory are merged (rückwärtskompatibel).
    ///
    /// # Errors
    /// Returns `DbError::Serialization` if any file cannot be parsed,
    /// or `DbError::Config` if the db root doesn't exist.
    pub fn load(config: YamlDbConfig) -> DbResult<Self> {
        Self::load_layers(config, None)
    }

    /// Loads eine einzelne benannte Datenbank-Datei (z. B. `skill_db.yml`) aus jedem
    /// Layer-Verzeichnis mit Precedence (letzter Layer gewinnt). Layer, die die
    /// Datei nicht enthalten, werden übersprungen.
    ///
    /// # Errors
    /// Returns `DbError::Serialization` if any file cannot be parsed,
    /// or `DbError::Config` if the db root doesn't exist.
    pub fn load_named(config: YamlDbConfig, file_name: &str) -> DbResult<Self> {
        Self::load_layers(config, Some(file_name))
    }

    fn load_layers(config: YamlDbConfig, file_name: Option<&str>) -> DbResult<Self> {
        info!("Loading YAML database from: {}", config.db_root.display());

        if !config.db_root.exists() {
            return Err(DbError::Config(format!(
                "Database root does not exist: {}",
                config.db_root.display()
            )));
        }

        let mut merged_entries = HashMap::new();
        let mut final_header = None;

        for layer in &config.layers {
            let layer_dir = config.db_root.join(layer);
            if !layer_dir.exists() {
                debug!("Layer directory does not exist, skipping: {}", layer_dir.display());
                continue;
            }

            debug!("Processing layer: {}", layer);
            // Jeder Layer wird einzeln geladen. Ein defekter Layer (z. B. eine
            // YAML-Datei mit doppelten Keys) bricht den gesamten Ladevorgang
            // nicht ab – er wird nur gewarnt und übersprungen. Damit ist der
            // Boot robust gegen fehlerhafte Einzeldateien in den DB-Layern.
            let entries = match Self::load_layer(&layer_dir, &config.extension, file_name) {
                Ok(e) => e,
                Err(e) => {
                    warn!(
                        "Layer '{}' konnte nicht geladen werden ({}), wird übersprungen",
                        layer, e
                    );
                    continue;
                }
            };

            // Layer ohne die angeforderte Datei überspringen (nur bei load_named relevant)
            if file_name.is_some() && entries.body.is_empty() {
                continue;
            }

            // Merge entries - later layers override earlier ones (raw values with Copy/Clear)
            for (id, entry_value) in entries.body {
                merged_entries.insert(id, entry_value);
            }

            // Header from highest precedence layer wins
            final_header = Some(entries.header);
        }

        // Resolve Copy references after all layers are merged
        let resolved_raw = Self::resolve_copies(merged_entries)?;

        // Extract final data (without Copy/Clear) for storage
        let mut final_entries = HashMap::new();
        for (id, entry_value) in resolved_raw {
            let mut data = entry_value;
            // Remove Copy and Clear fields from final data
            if let Value::Mapping(ref mut map) = data {
                map.remove(Value::String("Copy".to_string()));
                map.remove(Value::String("Clear".to_string()));
            }
            final_entries.insert(id, data);
        }

        info!(
            "Loaded {} entries from {} layers",
            final_entries.len(),
            config.layers.len()
        );

        Ok(Self {
            entries: final_entries,
            header: final_header,
        })
    }

    /// Loads a single layer directory.
    ///
    /// If `file_name` is `Some(...)`, only that file is loaded; otherwise every
    /// `*.{extension}` file in the directory is loaded.
    fn load_layer(dir: &Path, extension: &str, file_name: Option<&str>) -> DbResult<YamlDatabase<T>> {
        let mut all_entries = BTreeMap::new();
        let mut header = None;

        for entry in std::fs::read_dir(dir)
            .map_err(|e| DbError::Config(format!("Failed to read directory {}: {}", dir.display(), e)))?
        {
            let entry = entry.map_err(|e| DbError::Config(format!("Failed to read directory entry: {}", e)))?;
            let path = entry.path();

            if let Some(name) = file_name {
                if path.file_name().and_then(|s| s.to_str()) != Some(name) {
                    continue;
                }
            } else if path.extension().and_then(|s| s.to_str()) != Some(extension) {
                continue;
            }

            debug!("Loading file: {}", path.display());
            match Self::load_file(&path) {
                Ok((file_header, file_entries)) => {
                    if header.is_none() {
                        header = Some(file_header);
                    }
                    for (id, yaml_entry) in file_entries {
                        all_entries.insert(id, yaml_entry);
                    }
                }
                Err(e) => {
                    return Err(DbError::Serialization(format!(
                        "Datei '{}' konnte nicht geladen werden: {e}",
                        path.display()
                    )));
                }
            }
        }

        Ok(YamlDatabase {
            header: header.unwrap_or_else(|| YamlHeader {
                db_type: "unknown".to_string(),
                version: 1,
                description: None,
            }),
            body: all_entries,
        })
    }

    /// Loads a single YAML file.
    ///
    /// The `Body` section accepts two shapes, matching real rAthena YAML DBs:
    ///   * ID-keyed mapping: `Body: { 1001: { Name: "Apple", ... } }`
    ///   * Sequence of entries with an explicit `Id` field:
    ///     `Body: [ { Id: 1001, Name: "Apple", ... }, ... ]`
    fn load_file(path: &Path) -> DbResult<(YamlHeader, BTreeMap<T, Value>)> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| DbError::Serialization(format!("Failed to read {}: {}", path.display(), e)))?;

        let value: Value = parse_yaml_lossy(&content)
            .map_err(|e| DbError::Serialization(format!("Failed to parse YAML {}: {}", path.display(), e)))?;

        // Extract header
        let header: YamlHeader = serde_yaml::from_value(value.get("Header").cloned().unwrap_or_default())
            .map_err(|e| DbError::Serialization(format!("Invalid Header in {}: {}", path.display(), e)))?;

        // Extract body - support both ID-keyed mapping and Id-field sequence
        let body_value = value.get("Body").cloned().unwrap_or_default();
        let mut body = BTreeMap::new();
        match body_value {
            Value::Sequence(items) => {
                for item in items {
                    let (id, data) = Self::sequence_entry_to_id_value(&item)?;
                    body.insert(id, data);
                }
            }
            Value::Mapping(map) => {
                for (key, val) in map {
                    let id: T = serde_yaml::from_value(key)
                        .map_err(|e| DbError::Serialization(format!("Invalid Body ID in {}: {}", path.display(), e)))?;
                    body.insert(id, val);
                }
            }
            Value::Null => {}
            other => {
                return Err(DbError::Serialization(format!(
                    "Invalid Body shape in {}: expected mapping or sequence, got {:?}",
                    path.display(),
                    other
                )));
            }
        }

        Ok((header, body))
    }

    /// Converts a sequence entry `{ Id: <key>, Name: ..., Copy?, Clear? ... }` into
    /// `(id, data)` where `data` is the entry without its `Id` field.
    fn sequence_entry_to_id_value(item: &Value) -> DbResult<(T, Value)> {
        let map = item
            .as_mapping()
            .ok_or_else(|| DbError::Serialization("Invalid Body sequence entry: expected a mapping".to_string()))?;
        let id_value = map
            .iter()
            .find_map(|(k, v)| {
                if k.as_str() == Some("Id") {
                    Some(v.clone())
                } else {
                    None
                }
            })
            .ok_or_else(|| DbError::Serialization("Invalid Body sequence entry: missing 'Id' field".to_string()))?;
        let id: T = serde_yaml::from_value(id_value)
            .map_err(|e| DbError::Serialization(format!("Invalid Body sequence entry 'Id': {e}")))?;
        let mut data = serde_yaml::Mapping::new();
        for (k, v) in map {
            if k.as_str() != Some("Id") {
                data.insert(k.clone(), v.clone());
            }
        }
        Ok((id, Value::Mapping(data)))
    }

    /// Resolves Copy references across all entries.
    ///
    /// Performs a topological-like resolution: for each entry with a Copy,
    /// merges the base entry's fields into it, recursively.
    fn resolve_copies(entries: HashMap<T, Value>) -> DbResult<HashMap<T, Value>> {
        let mut resolved = HashMap::new();
        let mut visiting = HashSet::new();

        // Collect all keys first to avoid borrow issues
        let keys: Vec<T> = entries.keys().cloned().collect();

        for id in keys {
            let entry = entries.get(&id).cloned().unwrap_or(Value::Null);
            let resolved_entry = Self::resolve_entry(&id, &entry, &entries, &mut resolved, &mut visiting)?;
            resolved.insert(id, resolved_entry);
        }

        Ok(resolved)
    }

    fn resolve_entry(
        id: &T,
        entry: &Value,
        all_entries: &HashMap<T, Value>,
        resolved: &mut HashMap<T, Value>,
        visiting: &mut HashSet<T>,
    ) -> DbResult<Value> {
        // Check for circular references
        if visiting.contains(id) {
            return Err(DbError::Config(format!(
                "Circular Copy reference detected for id: {:?}",
                id
            )));
        }

        // If already resolved, return it
        if let Some(resolved_entry) = resolved.get(id) {
            return Ok(resolved_entry.clone());
        }

        // Extract Copy field if present
        let copy_id = entry
            .get("Copy")
            .and_then(|v| serde_yaml::from_value::<T>(v.clone()).ok());

        let mut base = match copy_id {
            Some(ref copy_id) => {
                visiting.insert(id.clone());

                // Get the base entry (either already resolved or from all_entries)
                let base_entry = if let Some(resolved_base) = resolved.get(copy_id) {
                    resolved_base.clone()
                } else if let Some(raw_base) = all_entries.get(copy_id) {
                    Self::resolve_entry(copy_id, raw_base, all_entries, resolved, visiting)?
                } else {
                    warn!("Copy target {:?} not found for {:?}", copy_id, id);
                    Value::Null
                };

                visiting.remove(id);
                base_entry
            }
            None => entry.clone(),
        };

        // Merge current entry on top of base
        if let (Value::Mapping(base_map), Value::Mapping(entry_map)) = (&mut base, entry) {
            for (key, value) in entry_map {
                let key_str = key.as_str().unwrap_or("");
                // Skip Copy and Clear fields during merge
                if key_str != "Copy" && key_str != "Clear" {
                    base_map.insert(key.clone(), value.clone());
                }
            }

            // Handle Clear - remove specified fields
            if let Some(Value::Sequence(clear_list)) = entry.get("Clear") {
                for clear_item in clear_list {
                    if let Some(field) = clear_item.as_str() {
                        base_map.remove(Value::String(field.to_string()));
                    }
                }
            }
        }

        Ok(base)
    }

    /// Erstellt eine leere YamlDb (ohne Einträge, ohne Header).
    pub fn empty() -> Self {
        Self {
            entries: HashMap::new(),
            header: None,
        }
    }

    /// Returns the header from the highest-precedence file.
    #[must_use]
    pub fn header(&self) -> Option<&YamlHeader> {
        self.header.as_ref()
    }

    /// Returns all entries as an iterator.
    pub fn entries(&self) -> impl Iterator<Item = (&T, &Value)> {
        self.entries.iter()
    }

    /// Returns an entry by ID.
    #[must_use]
    pub fn get(&self, id: &T) -> Option<&Value> {
        self.entries.get(id)
    }

    /// Returns the number of entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns true if the database is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Fügt alle Einträge einer anderen `YamlDb` ein. Bei doppelten IDs gewinnt
    /// der Eintrag aus `other` (später geladene Layer/Dateien haben höhere
    /// Priorität, analog zu rAthenas Import-Präzedenz).
    pub fn extend(&mut self, other: YamlDb<T>) {
        let YamlDb { entries, header } = other;
        for (id, value) in entries {
            self.entries.insert(id, value);
        }
        if self.header.is_none() {
            self.header = header;
        }
    }
}

/// Convenience function to load a database with default config.
///
/// # Errors
/// Returns `DbError` if loading fails.
pub fn load_yaml_db<T>(db_root: impl Into<PathBuf>) -> DbResult<YamlDb<T>>
where
    T: Clone + Ord + std::hash::Hash + for<'de> Deserialize<'de> + Serialize + std::fmt::Debug + Default,
{
    YamlDb::load(YamlDbConfig::new(db_root))
}

#[cfg(test)]
mod tests {

    use super::*;
    use serde::{Deserialize, Serialize};
    use std::fs;
    use tempfile::TempDir;

    #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
    struct TestId(u32);

    #[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
    #[expect(dead_code, reason = "Test helper struct for potential future use")]
    struct TestItem {
        id: TestId,
        name: String,
        value: u32,
    }

    fn create_test_db_structure(temp_dir: &TempDir) -> std::io::Result<()> {
        // Create layer directories
        fs::create_dir_all(temp_dir.path().join("pre-re"))?;
        fs::create_dir_all(temp_dir.path().join("re"))?;
        fs::create_dir_all(temp_dir.path().join("import"))?;

        // pre-re/item.yml
        fs::write(
            temp_dir.path().join("pre-re/item.yml"),
            r#"
Header:
  Type: "item_db"
  Version: 1
Body:
  1001:
    Name: "Apple"
    Value: 10
  1002:
    Name: "Banana"
    Value: 20
"#,
        )?;

        // re/item.yml (overrides pre-re)
        fs::write(
            temp_dir.path().join("re/item.yml"),
            r#"
Header:
  Type: "item_db"
  Version: 2
Body:
  1002:
    Name: "Banana (Renewal)"
    Value: 25
  1003:
    Name: "Cherry"
    Value: 30
"#,
        )?;

        // import/item.yml (highest precedence, uses Copy)
        fs::write(
            temp_dir.path().join("import/item.yml"),
            r#"
Header:
  Type: "item_db"
  Version: 3
Body:
  1003:
    Copy: 1001
    Name: "Cherry (Imported)"
  1004:
    Name: "Date"
    Value: 40
    Clear: ["Value"]
"#,
        )?;

        Ok(())
    }

    #[test]
    fn test_load_basic_layers() {
        let temp_dir = TempDir::new().expect("Failed to create temp dir");
        create_test_db_structure(&temp_dir).expect("Failed to create test DB structure");

        let db: YamlDb<TestId> =
            YamlDb::load(YamlDbConfig::new(temp_dir.path())).expect("Failed to load YAML database");

        assert_eq!(db.len(), 4);

        // 1001 from pre-re
        let e1001 = db.get(&TestId(1001)).expect("Entry 1001 should exist");
        assert_eq!(e1001["Name"], "Apple");
        assert_eq!(e1001["Value"], 10);

        // 1002 from re (overrides pre-re)
        let e1002 = db.get(&TestId(1002)).expect("Entry 1002 should exist");
        assert_eq!(e1002["Name"], "Banana (Renewal)");
        assert_eq!(e1002["Value"], 25);

        // 1003 from re, overridden by import with Copy from 1001
        let e1003 = db.get(&TestId(1003)).expect("Entry 1003 should exist");
        assert_eq!(e1003["Name"], "Cherry (Imported)");
        assert_eq!(e1003["Value"], 10); // Copied from 1001

        // 1004 from import with Clear
        let e1004 = db.get(&TestId(1004)).expect("Entry 1004 should exist");
        assert_eq!(e1004["Name"], "Date");
        assert!(e1004.get("Value").is_none()); // Cleared
    }

    #[test]
    fn test_header_from_highest_precedence() {
        let temp_dir = TempDir::new().expect("Failed to create temp dir");
        create_test_db_structure(&temp_dir).expect("Failed to create test DB structure");

        let db: YamlDb<TestId> =
            YamlDb::load(YamlDbConfig::new(temp_dir.path())).expect("Failed to load YAML database");

        let header = db.header().expect("Header should exist");
        assert_eq!(header.db_type, "item_db");
        assert_eq!(header.version, 3); // From import layer
    }

    #[test]
    fn test_copy_circular_detection() {
        let temp_dir = TempDir::new().expect("Failed to create temp dir");
        fs::create_dir_all(temp_dir.path().join("import")).expect("Failed to create import dir");

        // Circular copy: 1001 -> 1002 -> 1001
        fs::write(
            temp_dir.path().join("import/item.yml"),
            r#"
Header:
  Type: "item_db"
  Version: 1
Body:
  1001:
    Copy: 1002
    Name: "A"
  1002:
    Copy: 1001
    Name: "B"
"#,
        )
        .expect("Failed to write test YAML file");

        let result: DbResult<YamlDb<TestId>> = YamlDb::load(YamlDbConfig::new(temp_dir.path()));
        assert!(result.is_err());
        let err = result.expect_err("Expected error for circular copy");
        assert!(err.to_string().contains("Circular"));
    }

    #[test]
    fn test_clear_removes_fields() {
        let temp_dir = TempDir::new().expect("Failed to create temp dir");
        fs::create_dir_all(temp_dir.path().join("import")).expect("Failed to create import dir");

        fs::write(
            temp_dir.path().join("import/item.yml"),
            r#"
Header:
  Type: "item_db"
  Version: 1
Body:
  1001:
    Name: "Test"
    Value: 100
    Extra: "keep"
    Clear: ["Value"]
"#,
        )
        .expect("Failed to write test YAML file");

        let db: YamlDb<TestId> =
            YamlDb::load(YamlDbConfig::new(temp_dir.path())).expect("Failed to load YAML database");
        let entry = db.get(&TestId(1001)).expect("Entry 1001 should exist");
        assert_eq!(entry["Name"], "Test");
        assert!(entry.get("Value").is_none()); // Cleared
        assert_eq!(entry["Extra"], "keep"); // Not cleared
    }

    #[test]
    fn test_string_ids() {
        #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
        struct StringId(String);

        let temp_dir = TempDir::new().expect("Failed to create temp dir");
        fs::create_dir_all(temp_dir.path().join("import")).expect("Failed to create import dir");

        fs::write(
            temp_dir.path().join("import/skill.yml"),
            r#"
Header:
  Type: "skill_db"
  Version: 1
Body:
  "AL_HEAL":
    Name: "Heal"
    Level: 10
  "MG_FIREBOLT":
    Copy: "AL_HEAL"
    Name: "Fire Bolt"
"#,
        )
        .expect("Failed to write test YAML file");

        let db: YamlDb<StringId> =
            YamlDb::load(YamlDbConfig::new(temp_dir.path())).expect("Failed to load YAML database");
        assert_eq!(db.len(), 2);

        let heal = db
            .get(&StringId("AL_HEAL".to_string()))
            .expect("Entry AL_HEAL should exist");
        assert_eq!(heal["Name"], "Heal");

        let firebolt = db
            .get(&StringId("MG_FIREBOLT".to_string()))
            .expect("Entry MG_FIREBOLT should exist");
        assert_eq!(firebolt["Name"], "Fire Bolt");
        assert_eq!(firebolt["Level"], 10); // Copied from AL_HEAL
    }

    #[test]
    fn test_nonexistent_db_root() {
        let result: DbResult<YamlDb<TestId>> = YamlDb::load(YamlDbConfig::new("/nonexistent/path"));
        assert!(result.is_err());
        let err = result.expect_err("Expected error for nonexistent path");
        assert!(err.to_string().contains("does not exist"));
    }

    #[test]
    fn test_empty_layers() {
        let temp_dir = TempDir::new().expect("Failed to create temp dir");
        // Only create the root, no layer dirs
        let db: YamlDb<TestId> =
            YamlDb::load(YamlDbConfig::new(temp_dir.path())).expect("Failed to load YAML database");
        assert!(db.is_empty());
        assert!(db.header().is_none());
    }

    #[test]
    fn test_missing_body_section() {
        let temp_dir = TempDir::new().expect("Failed to create temp dir");
        fs::create_dir_all(temp_dir.path().join("import")).expect("Failed to create import dir");

        // File with Header but no Body
        fs::write(
            temp_dir.path().join("import/item.yml"),
            r#"
Header:
  Type: "item_db"
  Version: 1
"#,
        )
        .expect("Failed to write test YAML file");

        let db: YamlDb<TestId> =
            YamlDb::load(YamlDbConfig::new(temp_dir.path())).expect("Failed to load YAML database");
        assert!(db.is_empty());
        let header = db.header().expect("Header should exist");
        assert_eq!(header.version, 1);
    }

    #[test]
    fn test_custom_layers() {
        let temp_dir = TempDir::new().expect("Failed to create temp dir");
        fs::create_dir_all(temp_dir.path().join("custom1")).expect("Failed to create custom1 dir");
        fs::create_dir_all(temp_dir.path().join("custom2")).expect("Failed to create custom2 dir");

        fs::write(
            temp_dir.path().join("custom1/item.yml"),
            r#"
Header:
  Type: "item_db"
  Version: 1
Body:
  1001:
    Name: "First"
"#,
        )
        .expect("Failed to write test YAML file");

        fs::write(
            temp_dir.path().join("custom2/item.yml"),
            r#"
Header:
  Type: "item_db"
  Version: 2
Body:
  1001:
    Name: "Second"
  1002:
    Name: "Third"
"#,
        )
        .expect("Failed to write test YAML file");

        let config = YamlDbConfig::new(temp_dir.path()).with_layers(vec!["custom1".to_string(), "custom2".to_string()]);

        let db: YamlDb<TestId> = YamlDb::load(config).expect("Failed to load YAML database");
        assert_eq!(db.len(), 2);
        assert_eq!(
            db.get(&TestId(1001)).expect("Entry 1001 should exist")["Name"],
            "Second"
        );
        assert_eq!(db.get(&TestId(1002)).expect("Entry 1002 should exist")["Name"], "Third");
        let header = db.header().expect("Header should exist");
        assert_eq!(header.version, 2);
    }

    #[test]
    fn test_duplicate_key_last_wins() {
        // Ein Mapping mit doppeltem Key: der letzte Wert muss gewinnen
        // (gleiches Verhalten wie rAthenas rapidyaml). Ohne die
        // „last key wins“-Deduplizierung würde serde_yaml hier mit
        // DuplicateKeyError abbrechen und den gesamten Layer still ueberspringen.
        let temp_dir = TempDir::new().expect("Failed to create temp dir");
        fs::create_dir_all(temp_dir.path().join("import")).expect("Failed to create import dir");

        fs::write(
            temp_dir.path().join("import/item.yml"),
            r#"
Header:
  Type: "item_db"
  Version: 1
Body:
  1001:
    Name: "Erster"
    Name: "Zweiter"   # doppelter Key -> letzter Wert gewinnt
    Value: 42
"#,
        )
        .expect("Failed to write test YAML file");

        let db: YamlDb<TestId> =
            YamlDb::load(YamlDbConfig::new(temp_dir.path())).expect("Failed to load YAML database");

        assert_eq!(db.len(), 1);
        let entry = db.get(&TestId(1001)).expect("Entry 1001 should exist");
        assert_eq!(
            entry["Name"],
            Value::String("Zweiter".to_string()),
            "Doppelter Key muss den letzten Wert behalten"
        );
        assert_eq!(
            entry["Value"],
            Value::Number(42i64.into()),
            "Weitere Felder des Eintrags muessen erhalten bleiben"
        );
    }
}
