namespace Lavret.Diagnostics;

/// <summary>
/// What a diagnostic reports, as numbered by <c>ENGINE_DIAGNOSTIC_*</c>.
/// </summary>
public enum DiagnosticCode
{
    RendererInitialized,
    MissingResource,
    CapabilityUnavailable,
    DeviceLost,
    BindingError,
}

public enum DiagnosticSeverity
{
    Information,
    Warning,
}

/// <summary>
/// A problem or event the engine reported while it kept running.
/// </summary>
public sealed record Diagnostic(
    DiagnosticCode Code,
    DiagnosticSeverity Severity,
    string Message,
    IReadOnlyDictionary<string, string> Context)
{
    public override string ToString()
    {
        System.Text.StringBuilder text = new();
        text.Append(Severity).Append(' ').Append(Code).Append(": ").Append(Message);
        if (Context.Count == 0)
        {
            return text.ToString();
        }

        text.Append(" (");
        int index = 0;
        foreach ((string key, string value) in Context)
        {
            if (index++ > 0)
            {
                text.Append(", ");
            }

            text.Append(key).Append('=').Append(value);
        }

        return text.Append(')').ToString();
    }
}

/// <summary>
/// A failed engine call; <see cref="Status"/> is the <c>ENGINE_STATUS_*</c> value.
/// </summary>
public sealed class CoreException(uint status, string message) : Exception(message)
{
    public uint Status { get; } = status;
}