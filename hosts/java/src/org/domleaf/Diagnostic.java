package org.domleaf;

/**
 * An owned diagnostic snapshot. The exception field preserves host exception details when available.
 *
 * @param code Category of the reported condition.
 * @param severity Importance of the diagnostic.
 * @param message Human-readable description.
 * @param resourceUri Address of the resource being processed, if known.
 * @param componentUri Address of the component definition, if known.
 * @param bindingExpression Markup expression associated with the diagnostic, if known.
 * @param propertyPath Model property involved, if known.
 * @param windowId Associated window identifier, if known.
 * @param operationId Associated operation identifier, if known.
 * @param nativeError Platform error number, if supplied.
 * @param exception Original Java exception, when available.
 */
public record Diagnostic(
        Code code,
        Severity severity,
        String message,
        String resourceUri,
        String componentUri,
        String bindingExpression,
        String propertyPath,
        Long windowId,
        Long operationId,
        Long nativeError,
        Throwable exception) {
    /** Category assigned to a diagnostic. */
    public enum Code {
        /** The document contains invalid markup. */
        INVALID_MARKUP,
        /** A binding names a property that the model does not expose. */
        MISSING_PROPERTY,
        /** Reading a bound value failed. */
        BINDING_READ_FAILED,
        /** Writing a bound value failed. */
        BINDING_WRITE_FAILED,
        /** Converting a bound value failed. */
        CONVERSION_FAILED,
        /** The requested resource was absent. */
        RESOURCE_MISSING,
        /** The resource provider reported an error. */
        RESOURCE_FAILED,
        /** A command failed during evaluation or execution. */
        COMMAND_FAILED,
        /** The requested platform service is unavailable. */
        PLATFORM_UNAVAILABLE,
        /** The platform service reported a failure. */
        PLATFORM_FAILED,
        /** The operation is invalid in the current context. */
        INVALID_OPERATION,
        /** The caller used a thread-affine operation from another thread. */
        WRONG_THREAD,
        /** The engine encountered an internal error. */
        INTERNAL_FAILURE
    }

    /** Importance assigned to a diagnostic. */
    public enum Severity {
        /** An informational message. */
        INFORMATION,
        /** A condition that may require attention. */
        WARNING,
        /** An operation failed. */
        ERROR
    }
}