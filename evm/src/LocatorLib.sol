// SPDX-License-Identifier: Apache-2.0
pragma solidity 0.8.28;

/// Shared name and locator checks for the directory and for EvmWarden.
/// Both contracts store the same `{kind, data}` pair. This library is the
/// one place those checks live, so the two contracts cannot drift.
library LocatorLib {
    uint8 internal constant KIND_EVM_ADDRESS = 1;
    uint8 internal constant KIND_NATIVE_ID = 2;
    /// Kind 0 is "not set", the value `resolve` returns for a missing name.
    /// The pair `{0, 0}` is therefore the removal locator: writing it removes
    /// the name. Kind 0 with any non-zero data is refused (`BadKind`).
    uint8 internal constant KIND_NONE = 0;

    error EmptyName();
    /// A name is 1 to 32 bytes of `[a-z0-9._:-]`, left-aligned, zero-padded.
    error BadName(bytes32 name);
    error BadKind(uint8 kind);
    error ZeroLocator();
    error DirtyAddress(bytes32 data);

    /// A name or locator is valid when the name passes `checkName` and the pair
    /// is a kind 1 or 2 locator, or the removal locator `{0, 0}`.
    function check(bytes32 name, uint8 kind, bytes32 data) internal pure {
        checkName(name);
        if (isRemoval(kind, data)) return;
        if (kind == KIND_EVM_ADDRESS) {
            if (uint256(data) >> 160 != 0) revert DirtyAddress(data);
            if (uint160(uint256(data)) == 0) revert ZeroLocator();
            return;
        }
        if (kind == KIND_NATIVE_ID) {
            if (data == bytes32(0)) revert ZeroLocator();
            return;
        }
        revert BadKind(kind);
    }

    function isRemoval(uint8 kind, bytes32 data) internal pure returns (bool) {
        return kind == KIND_NONE && data == bytes32(0);
    }

    /// Same set as native Atlas 1.0.0 (a bytes32 caps the length at 32).
    /// No upper case, no space, nothing outside ASCII, so two names that look
    /// alike cannot be two entries. Bytes after the first zero must be zero.
    function checkName(bytes32 name) internal pure {
        if (name == bytes32(0)) revert EmptyName();
        bool ended;
        for (uint256 i = 0; i < 32; i++) {
            uint8 b = uint8(name[i]);
            if (b == 0) {
                ended = true;
                continue;
            }
            if (ended || !_allowed(b)) revert BadName(name);
        }
    }

    function _allowed(uint8 b) private pure returns (bool) {
        return (b >= 0x61 && b <= 0x7a) // a-z
            || (b >= 0x30 && b <= 0x39) // 0-9
            || b == 0x2e // .
            || b == 0x5f // _
            || b == 0x3a // :
            || b == 0x2d; // -
    }
}
