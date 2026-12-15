package org.domleaf;

/** The engine refused or failed a call. */
public final class DomleafException extends RuntimeException {
    /** SDK failure category. */
    private final ErrorCode code;
    /** Native error number when available. */
    private final Long nativeError;

    /**
     * Keep the supplied SDK failure category, message and optional native error number.
     *
     * @param code SDK category for the failure.
     * @param message Human-readable description.
     */
    public DomleafException(ErrorCode code, String message) {
        this(code, message, null);
    }

    /**
     * Keep the supplied SDK failure category, message and optional native error number.
     *
     * @param code SDK category for the failure.
     * @param message Human-readable description.
     * @param nativeError The backend's original error number, when supplied by the platform.
     */
    public DomleafException(ErrorCode code, String message, Long nativeError) {
        super(message);
        this.code = code;
        this.nativeError = nativeError;
    }

    /** {@return the SDK category for this failure} */
    public ErrorCode code() {
        return code;
    }

    /** {@return the native error number, or {@code null} if the platform provided none} */
    public Long nativeError() {
        return nativeError;
    }
}