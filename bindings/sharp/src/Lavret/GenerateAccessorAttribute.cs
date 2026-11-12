namespace Lavret;

/// <summary>
/// Lets pages read and write the properties of the class.
/// </summary>
[AttributeUsage(AttributeTargets.Class, AllowMultiple = false)]
public sealed class GenerateAccessorAttribute : Attribute
{
}