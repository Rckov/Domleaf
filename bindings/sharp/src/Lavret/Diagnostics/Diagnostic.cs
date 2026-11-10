namespace Lavret.Diagnostics;

public enum DiagnosticSeverity
{
    Information,
    Warning,
    Error,
}

public sealed record Diagnostic(
    uint Code,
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

public sealed class CoreException(uint status, string message) : Exception(message)
{
    public uint Status { get; } = status;
}