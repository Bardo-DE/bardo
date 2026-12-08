//! Where credentials live (design/31 §4.6): the [`Secrets`] trait accountd files every
//! password, refresh token and key through. Refresh tokens and passwords never leave the
//! daemon: nothing here is reachable from a wire type.
//!
//! Every store files a credential under a key, and the key is written the same way in each (the
//! Secret Service's attributes):
//!
//! ```
//! use account_core::{SecretKey, SecretPurpose};
//! use account_core::AccountId;
//! use account_secrets::{Namespace, SERVICE, attributes, attributes_in};
//!
//! let key = SecretKey {
//!     account: AccountId::parse("cloud").expect("an id"),
//!     purpose: SecretPurpose::Password,
//! };
//! let filed = attributes(&key);
//! assert_eq!(
//!     (filed.service.as_str(), filed.account.as_str(), filed.purpose.as_str()),
//!     (SERVICE, "cloud", r#"{"kind":"password"}"#)
//! );
//!
//! // A host that keeps its own credentials names its own namespace; the accounts service's daemons keep
//! // `Namespace::ACCOUNTS`, which is what every constructor without a namespace uses.
//! let mailo = Namespace::parse("mailo/work").expect("a namespace");
//! assert_eq!(attributes_in(&mailo, &key).service, "mailo/work");
//! assert_eq!(attributes_in(&Namespace::ACCOUNTS, &key), filed);
//! ```
//!
//! The namespace is the `service` attribute (and the keyring-core service). `Oo7Secrets` and
//! `KeyringSecrets` file under `Namespace::ACCOUNTS`; `Oo7Secrets::in_namespace` and
//! `KeyringSecrets::in_namespace` take another.

mod attributes;
mod error;
#[cfg(feature = "keyring")]
mod keyring;
#[cfg(feature = "testing")]
mod memory;
mod namespace;
#[cfg(feature = "oo7")]
mod oo7;
#[cfg(any(target_os = "linux", target_os = "android"))]
mod sealed;
mod secrets;

pub use attributes::{SERVICE, SecretAttributes, attributes, attributes_in};
pub use error::SecretsError;
#[cfg(feature = "keyring")]
pub use keyring::{KeyringNamedSecrets, KeyringSecrets, StoreSecrets};
#[cfg(feature = "testing")]
pub use memory::MemorySecrets;
pub use namespace::{Namespace, NamespaceError};
#[cfg(feature = "oo7")]
pub use oo7::{Oo7KeyringSecrets, Oo7NamedSecrets, Oo7Secrets};
#[cfg(any(target_os = "linux", target_os = "android"))]
pub use sealed::sealed_key;
pub use secrets::Secrets;
