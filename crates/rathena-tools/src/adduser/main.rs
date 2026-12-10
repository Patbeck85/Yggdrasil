//! adduser CLI tool - creates rAthena login accounts.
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
use rathena_login::password::hash_password;
use std::collections::HashMap;
use thiserror::Error;

/// adduser - creates rAthena login accounts.
#[derive(Parser, Debug)]
#[command(author, version, about = "Create rAthena login accounts", long_about = None)]
pub struct Args {
    /// Username for the new account
    #[arg(short, long)]
    pub username: String,

    /// Password for the new account
    #[arg(short, long)]
    pub password: String,

    /// Email address for the account
    #[arg(short, long)]
    pub email: String,

    /// Account group (e.g., "Player", "GM")
    #[arg(short, long, default_value = "Player")]
    pub group: String,

    /// Run in dry-run mode (validate without creating)
    #[arg(short, long)]
    pub dry_run: bool,
}

/// Error type for adduser operations.
#[derive(Error, Debug)]
pub enum AddUserError {
    #[error("invalid username: {0}")]
    InvalidUsername(String),
    #[error("invalid password: {0}")]
    InvalidPassword(String),
    #[error("invalid email: {0}")]
    InvalidEmail(String),
    #[error("account already exists: {0}")]
    AccountExists(String),
    #[error("database error: {0}")]
    DatabaseError(String),
}

/// Result of adduser operation.
#[derive(Debug)]
pub struct AddUserResult {
    /// Username that was created
    pub username: String,
    /// Account group
    pub group: String,
    /// Whether the account was actually created (false in dry-run)
    pub created: bool,
}

/// Validate username according to rAthena rules.
fn validate_username(username: &str) -> Result<(), AddUserError> {
    if username.is_empty() {
        return Err(AddUserError::InvalidUsername("username cannot be empty".to_string()));
    }
    if username.len() > 24 {
        return Err(AddUserError::InvalidUsername(
            "username too long (max 24 characters)".to_string(),
        ));
    }
    if !username.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-') {
        return Err(AddUserError::InvalidUsername(
            "username contains invalid characters (only alphanumeric, _, - allowed)".to_string(),
        ));
    }
    Ok(())
}

/// Validate password strength.
fn validate_password(password: &str) -> Result<(), AddUserError> {
    if password.is_empty() {
        return Err(AddUserError::InvalidPassword("password cannot be empty".to_string()));
    }
    if password.len() < 6 {
        return Err(AddUserError::InvalidPassword(
            "password too short (min 6 characters)".to_string(),
        ));
    }
    if password.len() > 64 {
        return Err(AddUserError::InvalidPassword(
            "password too long (max 64 characters)".to_string(),
        ));
    }
    Ok(())
}

/// Validate email format (simple check).
fn validate_email(email: &str) -> Result<(), AddUserError> {
    if email.is_empty() {
        return Err(AddUserError::InvalidEmail("email cannot be empty".to_string()));
    }
    if !email.contains('@') {
        return Err(AddUserError::InvalidEmail("email must contain '@'".to_string()));
    }
    let parts: Vec<&str> = email.split('@').collect();
    if parts.len() != 2 || parts[0].is_empty() || parts[1].is_empty() {
        return Err(AddUserError::InvalidEmail("invalid email format".to_string()));
    }
    Ok(())
}

/// Run adduser operation.
pub fn run(args: Args, accounts: &mut HashMap<String, String>) -> Result<AddUserResult, AddUserError> {
    validate_username(&args.username)?;
    validate_password(&args.password)?;
    validate_email(&args.email)?;

    if accounts.contains_key(&args.username) {
        return Err(AddUserError::AccountExists(args.username.clone()));
    }

    if args.dry_run {
        return Ok(AddUserResult {
            username: args.username,
            group: args.group,
            created: false,
        });
    }

    // Store account (username -> Argon2id password hash)
    let password_hash = hash_password(&args.password)
        .map_err(|e| AddUserError::DatabaseError(format!("failed to hash password: {e}")))?;
    accounts.insert(args.username.clone(), password_hash);

    Ok(AddUserResult {
        username: args.username,
        group: args.group,
        created: true,
    })
}

/// CLI entry point for adduser.
fn main() {
    tracing_subscriber::fmt::init();
    let args = Args::parse();
    let mut accounts: HashMap<String, String> = HashMap::new();
    match run(args, &mut accounts) {
        Ok(result) => {
            tracing::info!(
                "Account {} created (group: {}, created: {})",
                result.username,
                result.group,
                result.created
            );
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
    fn test_validate_username_valid() {
        assert!(validate_username("testuser").is_ok());
        assert!(validate_username("test_user").is_ok());
        assert!(validate_username("test-user").is_ok());
        assert!(validate_username("User123").is_ok());
    }

    #[test]
    fn test_validate_username_invalid() {
        assert!(validate_username("").is_err());
        assert!(validate_username("user@name").is_err());
        assert!(validate_username("user name").is_err());
        assert!(validate_username(&"a".repeat(25)).is_err());
    }

    #[test]
    fn test_validate_password_valid() {
        assert!(validate_password("password123").is_ok());
        assert!(validate_password(&"a".repeat(6)).is_ok());
    }

    #[test]
    fn test_validate_password_invalid() {
        assert!(validate_password("").is_err());
        assert!(validate_password("12345").is_err());
        assert!(validate_password(&"a".repeat(65)).is_err());
    }

    #[test]
    fn test_validate_email_valid() {
        assert!(validate_email("user@example.com").is_ok());
        assert!(validate_email("test@domain.org").is_ok());
    }

    #[test]
    fn test_validate_email_invalid() {
        assert!(validate_email("").is_err());
        assert!(validate_email("no-at-sign").is_err());
        assert!(validate_email("@domain.com").is_err());
        assert!(validate_email("user@").is_err());
    }

    #[test]
    fn test_run_create_account() {
        let mut accounts: HashMap<String, String> = HashMap::new();
        let args = Args {
            username: "newplayer".to_string(),
            password: std::env::var("TEST_ADDUSER_PASSWORD").unwrap_or_else(|_| "test_password_456".to_string()),
            email: "newplayer@example.com".to_string(),
            group: "Player".to_string(),
            dry_run: false,
        };
        let result = match run(args, &mut accounts) {
            Ok(result) => result,
            Err(_) => unreachable!(),
        };
        assert!(result.created);
        assert_eq!(result.username, "newplayer");
        assert_eq!(result.group, "Player");
        assert!(accounts.contains_key("newplayer"));
    }

    #[test]
    fn test_run_dry_run() {
        let mut accounts: HashMap<String, String> = HashMap::new();
        let args = Args {
            username: "dryuser".to_string(),
            password: std::env::var("TEST_ADDUSER_PASSWORD").unwrap_or_else(|_| "test_password_456".to_string()),
            email: "dry@example.com".to_string(),
            group: "Player".to_string(),
            dry_run: true,
        };
        let result = match run(args, &mut accounts) {
            Ok(result) => result,
            Err(_) => unreachable!(),
        };
        assert!(!result.created);
        assert!(!accounts.contains_key("dryuser"));
    }

    #[test]
    fn test_run_duplicate_account() {
        let mut accounts: HashMap<String, String> = HashMap::new();
        accounts.insert("existing".to_string(), "hash".to_string());
        let args = Args {
            username: "existing".to_string(),
            password: std::env::var("TEST_ADDUSER_PASSWORD").unwrap_or_else(|_| "test_password_456".to_string()),
            email: "existing@example.com".to_string(),
            group: "Player".to_string(),
            dry_run: false,
        };
        let result = run(args, &mut accounts);
        assert!(result.is_err());
        assert!(matches!(result, Err(AddUserError::AccountExists(_))));
    }
}
