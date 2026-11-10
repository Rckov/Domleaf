namespace Lavret.Binding.Models;

/// <summary>
/// Generates the property accessor through which pages read and write a model class.
/// </summary>
[AttributeUsage(AttributeTargets.Class, AllowMultiple = false)]
public sealed class GenerateAccessorAttribute : Attribute
{
}