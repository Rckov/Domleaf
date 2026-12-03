package org.domleaf;

/** Identifies an SDK failure independently of the platform's native error number. */
public enum ErrorCode {
    /** An argument is outside the operation's contract. */
    INVALID_ARGUMENT,
    /** The caller used a thread-affine operation from another thread. */
    WRONG_THREAD,
    /** The operation is unavailable in the current state. */
    INVALID_STATE,
    /** The resource has been released. */
    DISPOSED,
    /** The requested operation is unavailable. */
    UNSUPPORTED,
    /** The platform cannot honor a requested option. */
    UNSUPPORTED_OPTION,
    /** The provider denied access. */
    ACCESS_DENIED,
    /** The requested resource does not exist. */
    NOT_FOUND,
    /** The operation required a new item, but an item already exists. */
    ALREADY_EXISTS,
    /** A stream or storage operation failed. */
    IO_FAILURE,
    /** A platform call failed. */
    PLATFORM_FAILURE,
    /** The loaded native library implements an incompatible ABI. */
    ABI_MISMATCH,
    /** The engine encountered an internal error. */
    INTERNAL_FAILURE;

    static ErrorCode of(int code) {
        return values()[code - 1];
    }
}