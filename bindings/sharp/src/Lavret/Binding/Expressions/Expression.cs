namespace Lavret.Binding.Expressions;

/// <summary>
/// Evaluates a parsed expression and records the property dependencies used by its binding.
/// </summary>
internal abstract class Expression
{
    // The only two boxes a boolean result ever needs, so evaluating a comparison allocates nothing.
    private static readonly object s_true = true;
    private static readonly object s_false = false;

    /// <summary>
    /// Evaluates to a value of any type, or null.
    /// </summary>
    public abstract object? Evaluate(in EvaluationContext context);

    /// <summary>
    /// Evaluates to the truth value of the result, with the same rules as <see cref="IsTrue"/>. Expressions that compute a boolean override it to avoid boxing.
    /// </summary>
    public virtual bool EvaluateBool(in EvaluationContext context) => IsTrue(Evaluate(context));

    /// <summary>
    /// The truth value of a value: null, false, empty text and zero of int, long, double, float or decimal are false, everything else is true.
    /// </summary>
    public static bool IsTrue(object? value)
    {
        return value switch
        {
            null => false,
            bool b => b,
            string s => s.Length > 0,
            int i => i != 0,
            long l => l != 0,
            double d => d != 0d,
            float f => f != 0f,
            decimal m => m != 0m,
            _ => true,
        };
    }

    /// <summary>
    /// Returns a shared box for a boolean.
    /// </summary>
    internal static object Box(bool value) => value ? s_true : s_false;
}