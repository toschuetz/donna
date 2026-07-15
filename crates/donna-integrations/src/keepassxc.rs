use crate::secrets::{SecretError, SecretStore};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Secret store backed by a local KeePassXC database via `keepassxc-cli`.
///
/// The master password is read once from the OS keyring under the
/// `keepassxc_password_ref` config key, falling back to a terminal prompt when
/// the keyring entry is absent. The database file path is configured in
/// `[keepassxc].database_path`.
#[derive(Debug, Clone)]
pub struct KeePassXcSecretStore {
    database_path: PathBuf,
    /// OS keyring reference used to look up the KeePassXC master password.
    password_ref: String,
}

impl KeePassXcSecretStore {
    pub fn new(database_path: impl Into<PathBuf>, password_ref: impl Into<String>) -> Self {
        Self {
            database_path: database_path.into(),
            password_ref: password_ref.into(),
        }
    }

    fn master_password(&self) -> Result<String, SecretError> {
        let entry = keyring::Entry::new("donna", &self.password_ref)
            .map_err(SecretError::Backend)?;
        match entry.get_password() {
            Ok(pw) => Ok(pw),
            Err(keyring::Error::NoEntry) => {
                rpassword::prompt_password("KeePassXC master password: ")
                    .map_err(|e| SecretError::Backend(keyring::Error::PlatformFailure(Box::new(e))))
            }
            Err(e) => Err(SecretError::Backend(e)),
        }
    }

    fn run_cli(
        &self,
        args: &[&str],
        stdin_input: Option<&str>,
    ) -> Result<String, KeePassXcError> {
        let password = self.master_password().map_err(KeePassXcError::Secret)?;

        let mut child = Command::new("keepassxc-cli")
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(KeePassXcError::Spawn)?;

        // Feed master password (and optional extra input) via stdin.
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

    fn db(&self) -> &Path {
        &self.database_path
    }
}

#[derive(Debug)]
enum KeePassXcError {
    Secret(SecretError),
    Spawn(std::io::Error),
    Io(std::io::Error),
    Cli(String),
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
        let db = self.db().to_str().unwrap_or_default().to_owned();
        let result = self.run_cli(
            &[
                "show",
                "--quiet",
                "--attributes",
                "password",
                "--show-protected",
                &db,
                reference,
            ],
            None,
        );
        match result {
            Ok(output) => Ok(Some(output.trim_end_matches(['\r', '\n']).to_owned())),
            Err(KeePassXcError::Cli(ref msg)) if msg.contains("Could not find entry") => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn set_secret(&self, reference: &str, value: &str) -> Result<(), SecretError> {
        let db = self.db().to_str().unwrap_or_default().to_owned();

        // Try edit first; if the entry does not exist, add it.
        let edit_result = self.run_cli(
            &["edit", "--quiet", "--password-prompt", &db, reference],
            Some(value),
        );

        match edit_result {
            Ok(_) => return Ok(()),
            Err(KeePassXcError::Cli(ref msg)) if msg.contains("Could not find entry") => {}
            Err(e) => return Err(e.into()),
        }

        self.run_cli(
            &["add", "--quiet", "--password-prompt", &db, reference],
            Some(value),
        )
        .map(|_| ())
        .map_err(Into::into)
    }

    fn delete_secret(&self, reference: &str) -> Result<(), SecretError> {
        let db = self.db().to_str().unwrap_or_default().to_owned();
        let result = self.run_cli(&["rm", "--quiet", &db, reference], None);
        match result {
            Ok(_) => Ok(()),
            Err(KeePassXcError::Cli(ref msg)) if msg.contains("Could not find entry") => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}
