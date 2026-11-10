namespace Lavret.Binding.Models;

[AttributeUsage(AttributeTargets.Class | AttributeTargets.Struct, AllowMultiple = false)]
public sealed class GenerateAccessorAttribute : Attribute
{
}