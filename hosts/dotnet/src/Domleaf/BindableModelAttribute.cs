namespace Domleaf;

/// <summary>
/// Lets pages read and write the properties of the class.
/// </summary>
[AttributeUsage(AttributeTargets.Class, AllowMultiple = false)]
public sealed class BindableModelAttribute : Attribute
{
}