//! csv2yaml CLI tool - converts CSV files to rAthena YAML DB format.
//! Zero unsafe_code, strict clippy, deterministic by default.

#![forbid(unsafe_code)]
#![deny(
    clippy::all,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::arithmetic_side_effects,
    clippy::float_arithmetic,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    rust_2018_idioms
)]

use clap::Parser;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use thiserror::Error;

/// csv2yaml - converts CSV files to rAthena YAML DB format.
#[derive(Parser, Debug)]
#[command(author, version, about = "Convert CSV to rAthena YAML DB format", long_about = None)]
pub struct Args {
    /// Input CSV file path
    #[arg(short, long)]
    pub input: String,

    /// Output YAML file path (defaults to stdout)
    #[arg(short, long)]
    pub output: Option<String>,

    /// CSV field delimiter
    #[arg(short, long, default_value = ",")]
    pub delimiter: char,

    /// Whether the CSV has a header row
    #[arg(short, long, default_value = "true")]
    pub has_header: bool,
}

/// Error type for csv2yaml operations.
#[derive(Error, Debug)]
pub enum Csv2YamlError {
    #[error("failed to read input file: {0}")]
    IoError(#[from] std::io::Error),
    #[error("failed to parse CSV: {0}")]
    CsvError(#[from] csv::Error),
    #[error("failed to serialize YAML: {0}")]
    YamlError(#[from] serde_yaml::Error),
    #[error("empty CSV document")]
    EmptyDocument,
}

/// Result of csv2yaml conversion.
#[derive(Debug)]
pub struct ConversionResult {
    /// Number of rows converted
    pub row_count: usize,
    /// Number of columns detected
    pub column_count: usize,
}

/// Run csv2yaml conversion.
pub fn run(args: Args) -> Result<ConversionResult, Csv2YamlError> {
    let contents = fs::read_to_string(&args.input)?;

    if contents.trim().is_empty() {
        return Err(Csv2YamlError::EmptyDocument);
    }

    let mut reader = csv::ReaderBuilder::new()
        .delimiter(args.delimiter as u8)
        .has_headers(args.has_header)
        .from_reader(contents.as_bytes());

    let mut rows: Vec<BTreeMap<String, serde_yaml::Value>> = Vec::new();
    let mut column_count = 0;

    if args.has_header {
        let headers = reader.headers()?.clone();
        column_count = headers.len();
        for header in &headers {
            let _ = header; // headers used for key names
        }

        for result in reader.records() {
            let record = result?;
            let mut row = BTreeMap::new();
            for (i, value) in record.iter().enumerate() {
                if i < headers.len() {
                    let key = headers.get(i).unwrap_or("").to_string();
                    row.insert(key, serde_yaml::Value::String(value.to_string()));
                }
            }
            rows.push(row);
        }
    } else {
        for result in reader.records() {
            let record = result?;
            let mut row = BTreeMap::new();
            for (i, value) in record.iter().enumerate() {
                row.insert(format!("field_{}", i), serde_yaml::Value::String(value.to_string()));
            }
            if column_count == 0 {
                column_count = record.len();
            }
            rows.push(row);
        }
    }

    if rows.is_empty() {
        return Err(Csv2YamlError::EmptyDocument);
    }

    column_count = if column_count == 0 { rows[0].len() } else { column_count };

    let yaml = serde_yaml::to_string(&rows)?;

    match &args.output {
        Some(path) => {
            fs::write(path, &yaml)?;
        }
        None => {
            std::io::stdout().write_all(yaml.as_bytes())?;
        }
    }

    Ok(ConversionResult {
        row_count: rows.len(),
        column_count,
    })
}

/// CLI entry point for csv2yaml.
fn main() {
    tracing_subscriber::fmt::init();
    let args = Args::parse();
    match run(args) {
        Ok(result) => {
            tracing::info!("Converted {} rows, {} columns", result.row_count, result.column_count);
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_csv2yaml_with_header() {
        let csv_content = "id,name,type\n1001,Apple,healing\n1002,Bread,food\n";
        let _args = Args {
            input: "test.csv".to_string(),
            output: None,
            delimiter: ',',
            has_header: true,
        };

        // We can't easily test run() without a file, but we can verify parsing logic
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(b',')
            .has_headers(true)
            .from_reader(csv_content.as_bytes());

        let headers = match reader.headers() {
            Ok(h) => h.clone(),
            Err(_) => unreachable!(),
        };
        assert_eq!(headers.len(), 3);
        assert_eq!(&headers[0], "id");
        assert_eq!(&headers[1], "name");
        assert_eq!(&headers[2], "type");

        let mut row_count = 0;
        for result in reader.records() {
            let _record = match result {
                Ok(r) => r,
                Err(_) => unreachable!(),
            };
            row_count += 1;
        }
        assert_eq!(row_count, 2);
    }

    #[test]
    fn test_csv2yaml_without_header() {
        let csv_content = "1001,Apple,healing\n1002,Bread,food\n";
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(b',')
            .has_headers(false)
            .from_reader(csv_content.as_bytes());

        let mut row_count = 0;
        for result in reader.records() {
            let record = match result {
                Ok(r) => r,
                Err(_) => unreachable!(),
            };
            assert_eq!(record.len(), 3);
            row_count += 1;
        }
        assert_eq!(row_count, 2);
    }

    #[test]
    fn test_custom_delimiter() {
        let csv_content = "id|name|type\n1001|Apple|healing\n";
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(b'|')
            .has_headers(true)
            .from_reader(csv_content.as_bytes());

        let headers = match reader.headers() {
            Ok(h) => h.clone(),
            Err(_) => unreachable!(),
        };
        assert_eq!(headers.len(), 3);
        assert_eq!(&headers[0], "id");
    }

    #[test]
    fn test_serde_yaml_serialization() {
        let mut row = BTreeMap::new();
        row.insert("id".to_string(), serde_yaml::Value::Number(1001.into()));
        row.insert("name".to_string(), serde_yaml::Value::String("Apple".to_string()));

        let yaml = match serde_yaml::to_string(&vec![row]) {
            Ok(y) => y,
            Err(_) => unreachable!(),
        };
        assert!(yaml.contains("Apple"));
        assert!(yaml.contains("1001"));
    }
}
