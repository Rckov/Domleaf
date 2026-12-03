package org.domleaf;

/** A model exposes named properties to markup and notifies bound views after mutations. */
public abstract class Model {
    volatile Application application;

    /**
     * Read a named property as a scalar, command, list, model or null. Throw NoSuchElementException for an unknown name.
     *
     * @param name Name of the property exposed to bindings.
     * @return The property value.
     */
    public abstract Object read(String name);

    /**
     * Assign a bound value. Integers arrive as Long and real numbers as Double. Validate before mutation and call changed after success.
     *
     * @param name Name of the property exposed to bindings.
     * @param value Value supplied by the caller.
     */
    public void write(String name, Object value) {
        throw new IllegalArgumentException("Read-only property: " + name);
    }

    /**
     * Accept a bound boolean or the case-insensitive text true or false.
     *
     * @param value Value supplied by the caller.
     * @return The converted boolean value.
     */
    protected static boolean asBoolean(Object value) {
        if (value instanceof Boolean b) return b;
        if (value instanceof String s) {
            if ("true".equalsIgnoreCase(s.trim())) return true;
            if ("false".equalsIgnoreCase(s.trim())) return false;
        }
        throw new IllegalArgumentException("Expected a boolean.");
    }

    /**
     * Accept a signed integer, an integral real in range, or signed decimal text.
     *
     * @param value Value supplied by the caller.
     * @return The converted signed integer.
     */
    protected static long asLong(Object value) {
        if (value instanceof Long n) return n;
        if (value instanceof Double n && n >= -0x1p63 && n < 0x1p63 && Math.rint(n) == n) return n.longValue();
        if (value instanceof String s && s.trim().matches("[+-]?[0-9]+")) return Long.parseLong(s.trim());
        throw new IllegalArgumentException("Expected a signed 64-bit integer.");
    }

    /**
     * Notify after changing a property. An empty name invalidates the entire model.
     *
     * @param name Name of the property exposed to bindings.
     */
    protected final void changed(String name) {
        var app = application;
        if (app != null) app.changed(this, name);
    }
}