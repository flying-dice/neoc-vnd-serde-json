//! What `serde_json` says, in the terms of the API: where a text stopped, and the tree a value is written from.

use neoc_module::serde::{NonFinite, Options, Slot};
use serde::Serialize;

use crate::api::{DecodeError, EncodeError};
use crate::sorted;

/// What the bridge's walk says when a value nests past [`Options::max_depth`] (it starts the message).
const TOO_DEEP: &str = "value nests deeper than ";

/// How a value is written: JSON's rules, except that NaN and the infinities become `null` as `serde_json` writes
/// them (the linked module wrote them `null` too).
pub const ENCODE: Options = Options {
    non_finite: NonFinite::Allow,
    ..Options::JSON
};

/// The compact JSON of the value in `slot`, its objects' keys sorted, as bytes.
pub fn compact(slot: &Slot) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    sorted::write(slot, &mut out).map_err(|error| error.to_string())?;
    Ok(out)
}

/// The JSON of the value in `slot` over several lines, indented by two spaces, its objects' keys sorted: as a
/// `serde_json` tree, whose maps are sorted.
pub fn pretty(slot: &Slot) -> Result<Vec<u8>, String> {
    let tree = slot
        .serialize(sj::value::Serializer)
        .map_err(|error| error.to_string())?;
    Ok(format!("{tree:#}").into_bytes())
}

/// The error for a value nested past neoc's limit, which is what `serde_json` reads back.
pub fn too_deep() -> EncodeError {
    EncodeError::TooDeep {
        max_depth: u32::try_from(neoc_module::MAX_DEPTH).unwrap_or(u32::MAX),
    }
}

/// Whether the walk refused a value for nesting too deep.
pub fn is_too_deep(reason: &str) -> bool {
    reason.starts_with(TOO_DEEP)
}

/// The error for what `serde_json` said about a text (its message ends with ` at line L column C`): where it stopped
/// and why, as an `eof` when the text ended early.
pub fn decode_error(message: &str) -> DecodeError {
    let (reason, place) = message
        .rsplit_once(" at line ")
        .unwrap_or((message, "1 column 1"));
    let (line, column) = place.split_once(" column ").unwrap_or((place, "1"));
    let number = |text: &str| text.parse().unwrap_or(1);
    let (line, column, reason) = (number(line), number(column), reason.to_owned());
    if reason.starts_with("EOF while parsing") {
        DecodeError::Eof {
            line,
            column,
            reason,
        }
    } else {
        DecodeError::Syntax {
            line,
            column,
            reason,
        }
    }
}
