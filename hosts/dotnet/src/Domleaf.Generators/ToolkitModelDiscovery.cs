using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp.Syntax;

namespace Domleaf.Generators;

internal readonly record struct DiscoveredProperty(
    string Name,
    string DeclaringTypeDisplayName,
    string? WritableType = null,
    bool RejectNull = false)
{
    internal static DiscoveredProperty Writable(string name, string declaringType, ITypeSymbol type, bool? rejectNull)
    {
        bool needsNullCheck = type.IsReferenceType
            ? rejectNull ?? type.NullableAnnotation == NullableAnnotation.NotAnnotated
            : rejectNull == true && type.OriginalDefinition.SpecialType == SpecialType.System_Nullable_T;
        return new(name, declaringType, type.ToDisplayString(ModelAccessorGenerator.PropertyTypeFormat), needsNullCheck);
    }

    internal static bool? NullConstraint(INamedTypeSymbol? attribute) => attribute?.ToDisplayString() switch
    {
        "System.Diagnostics.CodeAnalysis.DisallowNullAttribute" => true,
        "System.Diagnostics.CodeAnalysis.AllowNullAttribute" => false,
        _ => null
    };
}

internal sealed class ToolkitModelDiscovery(Compilation compilation)
{
    private readonly INamedTypeSymbol? observable = compilation.GetTypeByMetadataName("CommunityToolkit.Mvvm.ComponentModel.ObservablePropertyAttribute");
    private readonly INamedTypeSymbol? relay = compilation.GetTypeByMetadataName("CommunityToolkit.Mvvm.Input.RelayCommandAttribute");
    private readonly INamedTypeSymbol? task = compilation.GetTypeByMetadataName("System.Threading.Tasks.Task");

    internal IEnumerable<DiscoveredProperty> Properties(ISymbol member)
    {
        foreach (AttributeData attribute in member.GetAttributes())
        {
            if (attribute.AttributeClass is not { } attributeType)
            {
                continue;
            }

            if (member is IFieldSymbol { IsStatic: false } field && SymbolEqualityComparer.Default.Equals(attributeType, observable))
            {
                string name = field.Name.StartsWith("m_", StringComparison.Ordinal)
                    ? field.Name.Substring(2) : field.Name.TrimStart('_');
                (bool obsoleteError, bool? rejectNull) = ForwardedAttributes(member);
                if (name.Length != 0 && !obsoleteError && ModelAccessorGenerator.IsBindableType(field.Type))
                {
                    name = char.ToUpperInvariant(name[0]) + name.Substring(1);
                    string declaringType = field.ContainingType.ToDisplayString(ModelAccessorGenerator.PropertyTypeFormat);
                    yield return DiscoveredProperty.Writable(name, declaringType, field.Type, rejectNull);
                }
            }
            else if (member is IMethodSymbol method && SymbolEqualityComparer.Default.Equals(attributeType, relay))
            {
                string name = method.Name;
                if (name.Length > 2 && name.StartsWith("On", StringComparison.Ordinal) && !char.IsLower(name[2]))
                {
                    name = name.Substring(2);
                }
                if (name.EndsWith("Async", StringComparison.Ordinal) && InheritsFrom(method.ReturnType, task))
                {
                    name = name.Substring(0, name.Length - "Async".Length);
                }

                string declaringType = method.ContainingType.ToDisplayString(ModelAccessorGenerator.PropertyTypeFormat);
                if (!ForwardedAttributes(member).ObsoleteError)
                {
                    yield return new DiscoveredProperty(name + "Command", declaringType);
                }
                if (attribute.NamedArguments.Any(option => option.Key == "IncludeCancelCommand" && option.Value.Value is true))
                {
                    yield return new DiscoveredProperty(name + "CancelCommand", declaringType);
                }
            }
        }
    }

    private static bool InheritsFrom(ITypeSymbol type, INamedTypeSymbol? baseType)
    {
        for (ITypeSymbol? current = type; current is not null; current = current.BaseType)
        {
            if (SymbolEqualityComparer.Default.Equals(current, baseType))
            {
                return true;
            }
        }

        return false;
    }

    private (bool ObsoleteError, bool? RejectNull) ForwardedAttributes(ISymbol member)
    {
        bool? rejectNull = null;
        foreach (SyntaxReference reference in member.DeclaringSyntaxReferences)
        {
            MemberDeclarationSyntax? declaration = reference.GetSyntax().FirstAncestorOrSelf<MemberDeclarationSyntax>();
            if (declaration is null)
            {
                continue;
            }

            IEnumerable<AttributeSyntax> attributes = declaration.AttributeLists
                .Where(list => list.Target?.Identifier.ValueText == "property")
                .SelectMany(list => list.Attributes);
            SemanticModel? model = null;
            foreach (AttributeSyntax attribute in attributes)
            {
                model ??= compilation.GetSemanticModel(reference.SyntaxTree);
                SymbolInfo info = model.GetSymbolInfo(attribute);
                ISymbol? symbol = info.Symbol ?? info.CandidateSymbols.FirstOrDefault();
                INamedTypeSymbol? type = symbol as INamedTypeSymbol ?? symbol?.ContainingType;
                if (type?.ToDisplayString() == "System.ObsoleteAttribute"
                    && attribute.ArgumentList?.Arguments.Any(argument =>
                        model.GetConstantValue(argument.Expression) is { HasValue: true, Value: true }) == true)
                {
                    return (true, null);
                }

                rejectNull ??= DiscoveredProperty.NullConstraint(type);
            }
        }

        return (false, rejectNull);
    }
}