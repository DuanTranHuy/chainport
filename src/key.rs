//! The operator's secret key, as the engine hands it to an adapter.

use std::fmt;
use zeroize::Zeroizing;

/// The secp256k1 group order `n`. A secret key must be in `1..n`.
const SECP256K1_ORDER: [u8; 32] = [
	0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFE,
	0xBA, 0xAE, 0xDC, 0xE6, 0xAF, 0x48, 0xA0, 0x3B, 0xBF, 0xD2, 0x5E, 0x8C, 0xD0, 0x36, 0x41, 0x41,
];

/// The operator key is not a usable secp256k1 secret key.
#[derive(Debug, thiserror::Error)]
#[error("the operator key is not a usable secp256k1 secret key")]
pub struct InvalidOperatorKey;

/// The operator's 32-byte secp256k1 secret key. Its memory is wiped on drop, and `Debug`
/// never shows it.
#[derive(Clone)]
pub struct OperatorKey(Zeroizing<[u8; 32]>);

impl OperatorKey {
	/// Parses 64 hex digits, with or without a `0x` prefix. `None` unless the value is a
	/// valid secp256k1 secret key (from 1 to the group order minus 1).
	pub fn from_hex(text: &str) -> Option<OperatorKey> {
		let digits = text.strip_prefix("0x").unwrap_or(text);
		if digits.len() != 64 {
			return None;
		}
		let mut secret = Zeroizing::new([0u8; 32]);
		hex::decode_to_slice(digits, secret.as_mut_slice()).ok()?;
		let in_range = *secret != [0u8; 32] && secret.as_slice() < SECP256K1_ORDER.as_slice();
		in_range.then_some(OperatorKey(secret))
	}

	/// The raw secret key bytes. Never log or show them.
	pub fn secret(&self) -> &[u8; 32] {
		&self.0
	}
}

impl fmt::Debug for OperatorKey {
	fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
		f.write_str("OperatorKey(****)")
	}
}
