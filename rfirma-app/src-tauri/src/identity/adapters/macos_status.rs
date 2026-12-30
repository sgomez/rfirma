//! Los `OSStatus` de Security.framework que rFirma distingue, como los nombra `SecBase.h`.

use security_framework_sys::base::{errSecAuthFailed, errSecDuplicateItem, errSecItemNotFound};

pub const USER_CANCELED: i32 = -128;
pub const AUTH_FAILED: i32 = errSecAuthFailed;
pub const DUPLICATE_ITEM: i32 = errSecDuplicateItem;
pub const ITEM_NOT_FOUND: i32 = errSecItemNotFound;
pub const INTERACTION_NOT_ALLOWED: i32 = -25308;
pub const INTERACTION_REQUIRED: i32 = -25315;
