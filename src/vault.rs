//! Runtime keys and hidden variables, in the login keychain. They are one item: macOS may ask for
//! permission once per item after an update, and once is enough.

use std::{collections::BTreeMap, sync::Mutex};

use security_framework::passwords::{
    delete_generic_password, get_generic_password, set_generic_password,
};

const ACCOUNT: &str = "Runtime keys and variables";
/// `errSecItemNotFound`.
const NOTHING: i32 = -25300;

type Secrets = BTreeMap<String, String>;

/// Blocks while macOS asks the user, so it is never used on the interface's thread.
pub struct Vault {
    service: String,
    /// Read once: each read may ask.
    known: Mutex<Option<Secrets>>,
}

pub fn key(id: &str) -> String {
    format!("key/{id}")
}

pub fn variable(tunnel: &str, name: &str) -> String {
    format!("variable/{tunnel}/{name}")
}

impl Vault {
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
            known: Mutex::new(None),
        }
    }

    fn with<T>(&self, f: impl FnOnce(&mut Secrets) -> T) -> Result<T, String> {
        let mut known = self.known.lock().unwrap_or_else(|e| e.into_inner());
        let secrets = match &mut *known {
            Some(secrets) => secrets,
            none => {
                let read = match get_generic_password(&self.service, ACCOUNT) {
                    Ok(bytes) => serde_json::from_slice(&bytes)
                        .map_err(|_| "The Keychain item is damaged".to_owned())?,
                    Err(why) if why.code() == NOTHING => Secrets::new(),
                    Err(why) => return Err(why.to_string()),
                };
                none.insert(read)
            }
        };
        Ok(f(secrets))
    }

    pub fn get(&self, name: &str) -> Result<Option<String>, String> {
        self.with(|s| s.get(name).cloned())
    }

    /// Makes several changes at once; `None` removes.
    pub fn change(&self, changes: Vec<(String, Option<String>)>) -> Result<(), String> {
        if changes.is_empty() {
            return Ok(());
        }
        let (bytes, empty) = self.with(|secrets| {
            let mut next = secrets.clone();
            for (name, value) in changes {
                match value {
                    Some(value) => next.insert(name, value),
                    None => next.remove(&name),
                };
            }
            (next.clone(), next.is_empty())
        })?;
        let done = if empty {
            match delete_generic_password(&self.service, ACCOUNT) {
                Err(why) if why.code() != NOTHING => Err(why.to_string()),
                _ => Ok(()),
            }
        } else {
            let text = serde_json::to_vec(&bytes).expect("plain data");
            set_generic_password(&self.service, ACCOUNT, &text).map_err(|why| why.to_string())
        };
        if done.is_ok() {
            *self.known.lock().unwrap_or_else(|e| e.into_inner()) = Some(bytes);
        }
        done
    }
}
