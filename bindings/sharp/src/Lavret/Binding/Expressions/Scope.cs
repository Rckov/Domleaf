namespace Lavret.Binding.Expressions;

/// <summary>
/// Resolves loop variables through nested scopes, starting with the innermost scope.
/// </summary>
internal sealed class Scope
{
    /// <summary>
    /// Creates a scope for one loop item.
    /// </summary>
    public Scope(string name, object? value, Scope? parent)
    {
        Name = name;
        Value = value;
        Parent = parent;
    }

    /// <summary>
    /// The variable name as written in <c>each="name in Items"</c>.
    /// </summary>
    public string Name { get; }

    /// <summary>
    /// The item the variable stands for.
    /// </summary>
    public object? Value { get; set; }

    /// <summary>
    /// The scope of the enclosing loop, or null.
    /// </summary>
    public Scope? Parent { get; }
}