package org.domleaf;

/** A bound command, optionally gated by its current parameter. */
@FunctionalInterface
public interface Command {
    /**
     * Run on the UI thread. The event is null for commands without a DOM event.
     *
     * @param parameter Argument supplied by the command binding.
     * @param event Event delivered to the command, or null for a command without an event.
     */
    void execute(Object parameter, DomEvent event);

    /**
     * Checks whether the command accepts the current parameter.
     *
     * @param parameter Argument supplied by the command binding.
     * @return True if the command can execute. The default returns true.
     */
    default boolean canExecute(Object parameter) {
        return true;
    }
}