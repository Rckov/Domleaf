using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Text;

namespace Domleaf.Generators;

internal readonly record struct DiscoveredProperty(string Name, string DeclaringTypeDisplayName, string? WritableType = null);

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
                if (name.Length != 0 && !ForwardsObsoleteError(member, compilation))
                {
                    name = char.ToUpperInvariant(name[0]) + name.Substring(1);
                    yield return new DiscoveredProperty(name, field.ContainingType.ToDisplayString(SymbolDisplayFormat.FullyQualifiedFormat),
                        field.Type.ToDisplayString(ModelAccessorGenerator.PropertyTypeFormat));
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

                string declaringType = method.ContainingType.ToDisplayString(SymbolDisplayFormat.FullyQualifiedFormat);
                if (!ForwardsObsoleteError(member, compilation))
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

    private static bool ForwardsObsoleteError(ISymbol member, Compilation compilation)
    {
        foreach (SyntaxReference reference in member.DeclaringSyntaxReferences)
        {
            var declaration = reference.GetSyntax().FirstAncestorOrSelf<MemberDeclarationSyntax>();
            if (declaration is null)
            {
                continue;
            }

            foreach (AttributeListSyntax list in declaration.AttributeLists)
            {
                if (list.Target?.Identifier.ValueText != "property")
                {
                    continue;
                }

                SemanticModel model = compilation.GetSemanticModel(reference.SyntaxTree);
                foreach (AttributeSyntax attribute in list.Attributes)
                {
                    SymbolInfo info = model.GetSymbolInfo(attribute);
                    ISymbol? symbol = info.Symbol ?? info.CandidateSymbols.FirstOrDefault();
                    INamedTypeSymbol? type = symbol as INamedTypeSymbol ?? symbol?.ContainingType;
                    if (type?.ToDisplayString() == "System.ObsoleteAttribute"
                        && attribute.ArgumentList?.Arguments.Any(argument =>
                            model.GetConstantValue(argument.Expression) is { HasValue: true, Value: true }) == true)
                    {
                        return true;
                    }
                }
            }
        }
        return false;
    }

}
