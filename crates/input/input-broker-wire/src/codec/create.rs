//! The body of `Create`: the kind, then what the kind needs.

use super::WireError;
use super::reader::{Reader, check_len};
use crate::kind::Kind;
use crate::limits::MAX_KEY_CODES;
use crate::message::Create;

pub(super) fn read(r: &mut Reader<'_>) -> Result<Create, WireError> {
    let code = r.u8()?;
    let kind = Kind::from_code(code).ok_or(WireError::Kind(code))?;
    let create = match kind {
        Kind::MouseGesturesTouchpad => Create::Touchpad,
        Kind::MouseGesturesWheel => Create::Wheel,
        Kind::MouseGesturesKeys => {
            Create::Keys(r.counted("the key list", MAX_KEY_CODES, Reader::u16)?)
        }
    };
    validate(&create)?;
    Ok(create)
}

/// What a kind carries must be within the caps.
pub(super) fn validate(create: &Create) -> Result<(), WireError> {
    match create {
        Create::Keys(codes) => check_len("the key list", codes.len(), MAX_KEY_CODES).map(drop),
        Create::Touchpad | Create::Wheel => Ok(()),
    }
}

pub(super) fn write(create: &Create, out: &mut Vec<u8>) -> Result<(), WireError> {
    validate(create)?;
    out.push(create.kind().code());
    match create {
        Create::Touchpad | Create::Wheel => {}
        Create::Keys(codes) => {
            out.push(check_len("the key list", codes.len(), MAX_KEY_CODES)?);
            for c in codes {
                out.extend_from_slice(&c.to_le_bytes());
            }
        }
    }
    Ok(())
}
