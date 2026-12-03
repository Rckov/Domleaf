package org.domleaf;

/** The engine refused or failed a call. */
public final class DomleafException extends RuntimeException {
    private final ErrorCode code;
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

    /** SDK category for the failure. */
    public ErrorCode code() {
        return code;
    }

    /** The backend's original error number, when supplied by the platform. */
    public Long nativeError() {
        return nativeError;
    }
}