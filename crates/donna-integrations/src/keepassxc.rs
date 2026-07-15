use crate::secrets::{SecretError, SecretStore};
use donna_config::KeePassXcDatabaseConfig;
use std::io::Write;
use std::process::{Command, Stdio};

/// Secret store backed by one or more KeePassXC databases via `keepassxc-cli`.
///
/// Each database entry in `[[keepassxc.databases]]` may carry an optional `prefix`.
/// - On `get_secret`: databases whose prefix matches the reference are tried first,
///   then prefix-less databases. The first hit wins.
/// - On `set_secret` / `delete_secret`: the first database whose prefix matches is
///   used; if none match, the first configured database is used.
/// - Master passwords are read from the OS keyring under the configured
///   `password_ref` (default: `"donna/keepassxc-master"`), with a terminal
///   fallback when no keyring entry exists yet.
#[derive(Debug, Clone)]
pub struct KeePassXcSecretStore {
    databases: Vec<KeePassXcDatabaseConfig>,
}

impl KeePassXcSecretStore {
    pub fn new(databases: Vec<KeePassXcDatabaseConfig>) -> Self {
        Self { databases }
    }
}

fn master_password(password_ref: &str) -> Result<String, SecretError> {
    let entry = keyring::Entry::new("donna", password_ref).map_err(SecretError::Backend)?;
    match entry.get_password() {
        Ok(pw) => Ok(pw),
        Err(keyring::Error::NoEntry) => rpassword::prompt_password(format!(
            "KeePassXC master password for {password_ref}: "
        ))
        .map_err(|e| SecretError::Backend(keyring::Error::PlatformFailure(Box::new(e)))),
        Err(e) => Err(SecretError::Backend(e)),
    }
}

fn run_cli(
    db: &KeePassXcDatabaseConfig,
    args: &[&str],
    stdin_input: Option<&str>,
) -> Result<String, KeePassXcError> {
    let password_ref = db
        .password_ref
        .as_deref()
        .unwrap_or("donna/keepassxc-master");
    let password = master_password(password_ref).map_err(KeePassXcError::Secret)?;

    let mut child = Command::new("keepassxc-cli")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(KeePassXcError::Spawn)?;

    if let Some(stdin) = child.stdin.as_mut() {
        let mut payload = password;
        payload.push('\n');
        if let Some(extra) = stdin_input {
            payload.push_str(extra);
            payload.push('\n');
        }
        stdin.write_all(payload.as_bytes()).map_err(KeePassXcError::Io)?;
    }

    let output = child.wait_with_output().map_err(KeePassXcError::Io)?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        return Err(KeePassXcError::Cli(stderr));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn db_path_str(db: &KeePassXcDatabaseConfig) -> String {
    db.path.to_str().unwrap_or_default().to_owned()
}

fn matches_prefix(db: &KeePassXcDatabaseConfig, reference: &str) -> bool {
    db.prefix
        .as_deref()
        .is_some_and(|prefix| reference.starts_with(prefix))
}

/// Databases whose prefix matches the reference first, then prefix-less ones.
fn read_order<'a>(
    databases: &'a [KeePassXcDatabaseConfig],
    reference: &str,
) -> impl Iterator<Item = &'a KeePassXcDatabaseConfig> {
    let matched = databases.iter().filter(|db| matches_prefix(db, reference));
    let fallback = databases.iter().filter(|db| db.prefix.is_none());
    matched.chain(fallback)
}

/// First database whose prefix matches, or the first database overall.
fn write_target<'a>(
    databases: &'a [KeePassXcDatabaseConfig],
    reference: &str,
) -> Option<&'a KeePassXcDatabaseConfig> {
    databases
        .iter()
        .find(|db| matches_prefix(db, reference))
        .or_else(|| databases.first())
}

#[derive(Debug)]
enum KeePassXcError {
    Secret(SecretError),
    Spawn(std::io::Error),
    Io(std::io::Error),
    Cli(String),
}

fn is_not_found(e: &KeePassXcError) -> bool {
    matches!(e, KeePassXcError::Cli(msg) if msg.contains("Could not find entry"))
}

impl From<KeePassXcError> for SecretError {
    fn from(e: KeePassXcError) -> Self {
        match e {
            KeePassXcError::Secret(inner) => inner,
            KeePassXcError::Spawn(io) | KeePassXcError::Io(io) => {
                SecretError::Backend(keyring::Error::PlatformFailure(Box::new(io)))
            }
            KeePassXcError::Cli(msg) => {
                let io = std::io::Error::other(msg);
                SecretError::Backend(keyring::Error::PlatformFailure(Box::new(io)))
            }
        }
    }
}

impl SecretStore for KeePassXcSecretStore {
    fn get_secret(&self, reference: &str) -> Result<Option<String>, SecretError> {
        for db in read_order(&self.databases, reference) {
            let db_path = db_path_str(db);
            let result = run_cli(
                db,
                &[
                    "show",
                    "--quiet",
                    "--attributes",
                    "password",
                    "--show-protected",
                    &db_path,
                    reference,
                ],
                None,
            );
            match result {
                Ok(output) => {
                    return Ok(Some(output.trim_end_matches(['\r', '\n']).to_owned()));
                }
                Err(ref e) if is_not_found(e) => continue,
                Err(e) => return Err(e.into()),
            }
        }
        Ok(None)
    }

    fn set_secret(&self, reference: &str, value: &str) -> Result<(), SecretError> {
        let db = write_target(&self.databases, reference)
            .ok_or_else(|| SecretError::Backend(keyring::Error::NoEntry))?;
        let db_path = db_path_str(db);

        // Try edit first; add if entry does not exist yet.
        let edit_result = run_cli(
            db,
            &["edit", "--quiet", "--password-prompt", &db_path, reference],
            Some(value),
        );
        match edit_result {
            Ok(_) => return Ok(()),
            Err(ref e) if is_not_found(e) => {}
            Err(e) => return Err(e.into()),
        }

        run_cli(
            db,
            &["add", "--quiet", "--password-prompt", &db_path, reference],
            Some(value),
        )
        .map(|_| ())
        .map_err(Into::into)
    }

    fn delete_secret(&self, reference: &str) -> Result<(), SecretError> {
        let db = write_target(&self.databases, reference)
            .ok_or_else(|| SecretError::Backend(keyring::Error::NoEntry))?;
        let db_path = db_path_str(db);
        match run_cli(db, &["rm", "--quiet", &db_path, reference], None) {
            Ok(_) => Ok(()),
            Err(ref e) if is_not_found(e) => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}
