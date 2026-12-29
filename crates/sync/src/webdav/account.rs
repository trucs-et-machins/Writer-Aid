//! Who signs in to a WebDAV place.

use std::fmt;

use super::Secret;
use super::place::Address;
use crate::encode::base64;
use crate::error::SyncError;

const BAD_USER: &str = "a user name has no colon and no line break";
const NO_PASSWORD: &str = "the user name or the app password is missing";

/// Who signs in, and where. The password is wiped when dropped; `Debug` shows nothing.
pub struct Account {
    address: Address,
    user: Secret,
    password: Secret,
}

impl fmt::Debug for Account {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<account>")
    }
}

impl Account {
    /// An account at `address`.
    ///
    /// # Errors
    /// `Address` for an empty user name or password, or a name HTTP cannot carry.
    pub fn new(address: Address, user: &str, password: &str) -> Result<Self, SyncError> {
        let (user, password) = (user.trim(), password.trim());
        if user.is_empty() || password.is_empty() {
            return Err(SyncError::Address(NO_PASSWORD));
        }
        if user.chars().any(|ch| ch == ':' || ch.is_control())
            || password.chars().any(char::is_control)
        {
            return Err(SyncError::Address(BAD_USER));
        }
        Ok(Self {
            address,
            user: Secret::new(user.to_owned()),
            password: Secret::new(password.to_owned()),
        })
    }

    /// Where it is.
    pub const fn address(&self) -> &Address {
        &self.address
    }

    /// The user name, to store encrypted.
    pub fn user(&self) -> &str {
        self.user.expose()
    }

    /// The app password, to store encrypted.
    pub fn password(&self) -> &str {
        self.password.expose()
    }

    /// Another handle on the same account; both are wiped when dropped.
    #[must_use]
    pub fn copy(&self) -> Self {
        Self {
            address: self.address.clone(),
            user: Secret::new(self.user().to_owned()),
            password: Secret::new(self.password().to_owned()),
        }
    }

    /// The `Authorization` header.
    pub(super) fn basic(&self) -> Secret {
        let pair = Secret::new(format!("{}:{}", self.user(), self.password()));
        let mut header = String::from("Basic ");
        let code = base64(pair.expose().as_bytes());
        header.reserve_exact(code.len());
        header.push_str(&code);
        Secret::new(header)
    }
}
