using System.Collections.Immutable;
using System.Security.Cryptography;
using System.Text;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Text;

namespace Domleaf.Generators;

/// <summary>
/// Generates the model accessor of every class marked with <c>[BindableModel]</c>.
/// </summary>
[Generator]
public sealed class ModelAccessorGenerator : IIncrementalGenerator
{
    private const string AttributeName = "Domleaf.Binding.BindableModelAttribute";

    internal static readonly SymbolDisplayFormat PropertyTypeFormat = SymbolDisplayFormat.FullyQualifiedFormat
        .AddMiscellaneousOptions(SymbolDisplayMiscellaneousOptions.IncludeNullableReferenceTypeModifier);

    private static readonly Lazy<string> s_accessorTemplate = new(static () =>
    {
        using Stream stream = typeof(ModelAccessorGenerator).Assembly
            .GetManifestResourceStream("Domleaf.Generators.Accessor.cs.template")!;
        using StreamReader reader = new(stream);
        return reader.ReadToEnd().Replace("\r\n", "\n");
    });

    private static readonly DiagnosticDescriptor s_unsupportedType = new(
        "DOMLEAF001",
        "Unsupported binding model",
        "Binding model '{0}' must be a top-level, non-generic, non-static class that is not file-local",
        "Domleaf.Generators",
        DiagnosticSeverity.Error,
        true);

    /// <inheritdoc/>
    public void Initialize(IncrementalGeneratorInitializationContext context)
    {
        IncrementalValuesProvider<ModelInfo> models = context.SyntaxProvider.ForAttributeWithMetadataName(
            AttributeName,
            static (node, _) => node is TypeDeclarationSyntax,
            static (syntax, _) => CreateModel(syntax));
        context.RegisterSourceOutput(models, static (output, model) => Emit(output, model));
    }

    private static ModelInfo CreateModel(GeneratorAttributeSyntaxContext syntax)
    {
        INamedTypeSymbol type = (INamedTypeSymbol)syntax.TargetSymbol;
        string displayName = type.ToDisplayString(SymbolDisplayFormat.FullyQualifiedFormat);
        if (type.TypeKind != TypeKind.Class || type.ContainingType is not null || type.Arity != 0
            || type.IsStatic || type.IsFileLocal)
        {
            Location location = ((TypeDeclarationSyntax)syntax.TargetNode).Identifier.GetLocation();
            return new ModelInfo(displayName, default, LocationInfo.From(location));
        }

        Compilation compilation = syntax.SemanticModel.Compilation;
        INamedTypeSymbol? obsoleteAttribute = compilation.GetTypeByMetadataName("System.ObsoleteAttribute");
        ToolkitModelDiscovery toolkit = new(compilation);
        HashSet<string> names = new(StringComparer.Ordinal);
        List<DiscoveredProperty> properties = [];
        for (INamedTypeSymbol? current = type;
            current is not null && current.SpecialType != SpecialType.System_Object;
            current = current.BaseType)
        {
            // The generated cast to the declaring type must also be valid in safe code.
            if (ContainsPointer(current))
            {
                continue;
            }

            foreach (ISymbol member in current.GetMembers())
            {
                if (member is IPropertySymbol property && IsBindable(property) && names.Add(property.Name)
                    && !IsObsoleteError(property, obsoleteAttribute) && !IsObsoleteError(property.GetMethod!, obsoleteAttribute))
                {
                    properties.Add(DescribeProperty(property, obsoleteAttribute));
                }
                else if (member is IFieldSymbol or IMethodSymbol && member.DeclaringSyntaxReferences.Length != 0)
                {
                    foreach (DiscoveredProperty generated in toolkit.Properties(member))
                    {
                        if (names.Add(generated.Name))
                        {
                            properties.Add(generated);
                        }
                    }
                }
            }
        }

        properties.Sort((left, right) => StringComparer.Ordinal.Compare(left.Name, right.Name));
        return new ModelInfo(displayName, new EquatableArray<DiscoveredProperty>([.. properties]), null);
    }

    private static DiscoveredProperty DescribeProperty(IPropertySymbol property, INamedTypeSymbol? obsoleteAttribute)
    {
        string declaringType = property.ContainingType.ToDisplayString(PropertyTypeFormat);
        if (property.SetMethod is not { DeclaredAccessibility: Accessibility.Public, IsInitOnly: false } setter
            || IsObsoleteError(setter, obsoleteAttribute))
        {
            return new DiscoveredProperty(property.Name, declaringType);
        }

        bool? rejectNull = property.GetAttributes().Concat(setter.Parameters[0].GetAttributes())
            .Select(attribute => DiscoveredProperty.NullConstraint(attribute.AttributeClass))
            .FirstOrDefault(constraint => constraint.HasValue);
        return DiscoveredProperty.Writable(property.Name, declaringType, property.Type, rejectNull);
    }

    private static bool IsObsoleteError(ISymbol symbol, INamedTypeSymbol? obsoleteAttribute)
    {
        foreach (AttributeData attribute in symbol.GetAttributes())
        {
            if (SymbolEqualityComparer.Default.Equals(attribute.AttributeClass, obsoleteAttribute)
                && attribute.ConstructorArguments.Length == 2 && attribute.ConstructorArguments[1].Value is true)
            {
                return true;
            }
        }

        return false;
    }

    private static bool IsBindable(IPropertySymbol property)
    {
        return !property.IsStatic
            && !property.IsIndexer
            && property.DeclaredAccessibility == Accessibility.Public
            && property.GetMethod is { DeclaredAccessibility: Accessibility.Public }
            && IsBindableType(property.Type);
    }

    internal static bool IsBindableType(ITypeSymbol type)
    {
        return !type.IsRefLikeType && !ContainsPointer(type);
    }

    private static bool ContainsPointer(ITypeSymbol type)
    {
        return type switch
        {
            IPointerTypeSymbol or IFunctionPointerTypeSymbol => true,
            IArrayTypeSymbol array => ContainsPointer(array.ElementType),
            INamedTypeSymbol named => named.TypeArguments.Any(ContainsPointer)
                || (named.ContainingType is not null && ContainsPointer(named.ContainingType)),
            _ => false
        };
    }

    private static void Emit(SourceProductionContext context, ModelInfo model)
    {
        if (model.UnsupportedAt is { } location)
        {
            context.ReportDiagnostic(Diagnostic.Create(s_unsupportedType, location.ToLocation(), model.TypeDisplayName));
            return;
        }

        StringBuilder readCases = new();
        StringBuilder writeCases = new();
        foreach (DiscoveredProperty property in model.Properties.Items)
        {
            string name = SymbolDisplay.FormatLiteral(property.Name, quote: true);
            string member = Identifier(property.Name);
            string receiver = $"(({property.DeclaringTypeDisplayName})_model)";
            readCases.AppendLine($$"""
                            case {{name}}:
                                value = {{receiver}}.{{member}};
                                return true;
                """);

            if (property.WritableType is { } writableType)
            {
                string nullCheck = property.RejectNull ? " || converted is null" : string.Empty;
                writeCases.AppendLine($$"""
                                case {{name}}:
                                {
                                    if (!global::Domleaf.Binding.Generated.ModelConvert.TryConvert<{{writableType}}>(value, out var converted){{nullCheck}})
                                    {
                                        return false;
                                    }

                                    {{receiver}}.{{member}} = converted;
                                    return true;
                                }
                    """);
            }
        }

        string source = s_accessorTemplate.Value
            .Replace("{{ModelType}}", model.TypeDisplayName)
            .Replace("            {{ReadCases}}\n", readCases.ToString())
            .Replace("            {{WriteCases}}\n", writeCases.ToString())
            .Replace("\r\n", "\n");
        context.AddSource(model.HintName, SourceText.From(source, Encoding.UTF8));
    }

    private static string Identifier(string name)
    {
        return SyntaxFacts.GetKeywordKind(name) == SyntaxKind.None ? name : "@" + name;
    }

    private sealed record ModelInfo(
        string TypeDisplayName,
        EquatableArray<DiscoveredProperty> Properties,
        LocationInfo? UnsupportedAt)
    {
        public string HintName
        {
            get
            {
                using SHA256 hash = SHA256.Create();
                byte[] digest = hash.ComputeHash(Encoding.UTF8.GetBytes(TypeDisplayName));
                return BitConverter.ToString(digest) + ".g.cs";
            }
        }
    }

    private sealed record LocationInfo(string FilePath, TextSpan Span, LinePositionSpan LineSpan)
    {
        public static LocationInfo From(Location location)
        {
            return new(location.SourceTree?.FilePath ?? string.Empty, location.SourceSpan, location.GetLineSpan().Span);
        }

        public Location ToLocation()
        {
            return Location.Create(FilePath, Span, LineSpan);
        }
    }

    private readonly struct EquatableArray<T>(ImmutableArray<T> items) : IEquatable<EquatableArray<T>>
        where T : IEquatable<T>
    {
        public ImmutableArray<T> Items => items.IsDefault ? [] : items;

        public bool Equals(EquatableArray<T> other)
        {
            return Items.AsSpan().SequenceEqual(other.Items.AsSpan());
        }

        public override bool Equals(object? obj)
        {
            return obj is EquatableArray<T> other && Equals(other);
        }

        public override int GetHashCode()
        {
            int hash = 17;
            foreach (T item in Items)
            {
                hash = unchecked((hash * 31) + item.GetHashCode());
            }

            return hash;
        }
    }
}