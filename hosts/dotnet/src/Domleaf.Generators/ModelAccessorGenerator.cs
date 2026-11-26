using System;
using System.Collections.Generic;
using System.Collections.Immutable;
using System.IO;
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
    private const string AttributeName = "Domleaf.BindableModelAttribute";

    private static readonly SymbolDisplayFormat s_propertyTypeFormat = SymbolDisplayFormat.FullyQualifiedFormat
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
            return new ModelInfo(string.Empty, string.Empty, displayName, default, LocationInfo.From(location));
        }

        Compilation compilation = syntax.SemanticModel.Compilation;
        INamedTypeSymbol? obsoleteAttribute = compilation.GetTypeByMetadataName("System.ObsoleteAttribute");
        INamedTypeSymbol? observable = compilation.GetTypeByMetadataName("CommunityToolkit.Mvvm.ComponentModel.ObservablePropertyAttribute");
        INamedTypeSymbol? relay = compilation.GetTypeByMetadataName("CommunityToolkit.Mvvm.Input.RelayCommandAttribute");
        INamedTypeSymbol? task = compilation.GetTypeByMetadataName("System.Threading.Tasks.Task");
        HashSet<string> names = new(StringComparer.Ordinal);
        List<PropertyInfo> properties = [];
        for (INamedTypeSymbol? current = type;
            current is not null && current.SpecialType != SpecialType.System_Object;
            current = current.BaseType)
        {
            foreach (ISymbol member in current.GetMembers())
            {
                if (member is IPropertySymbol property && IsBindable(property) && names.Add(property.Name)
                    && !IsObsoleteError(property, obsoleteAttribute) && !IsObsoleteError(property.GetMethod!, obsoleteAttribute))
                {
                    bool canWrite = property.SetMethod is { DeclaredAccessibility: Accessibility.Public, IsInitOnly: false } setter
                        && !IsObsoleteError(setter, obsoleteAttribute);
                    properties.Add(new PropertyInfo(
                        property.Name,
                        property.ContainingType.ToDisplayString(SymbolDisplayFormat.FullyQualifiedFormat),
                        canWrite ? property.Type.ToDisplayString(s_propertyTypeFormat) : null));
                }
                else if (member is IFieldSymbol or IMethodSymbol && member.DeclaringSyntaxReferences.Length != 0)
                {
                    foreach (PropertyInfo generated in ToolkitProperties(member, observable, relay, task, compilation))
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
        string namespaceName = type.ContainingNamespace.IsGlobalNamespace
            ? string.Empty
            : type.ContainingNamespace.ToDisplayString();
        return new ModelInfo(namespaceName, type.Name, displayName, new EquatableArray<PropertyInfo>([.. properties]), null);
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

    private static IEnumerable<PropertyInfo> ToolkitProperties(
        ISymbol member, INamedTypeSymbol? observable, INamedTypeSymbol? relay, INamedTypeSymbol? task, Compilation compilation)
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
                    yield return new PropertyInfo(name, field.ContainingType.ToDisplayString(SymbolDisplayFormat.FullyQualifiedFormat),
                        field.Type.ToDisplayString(s_propertyTypeFormat));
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
                    yield return new PropertyInfo(name + "Command", declaringType);
                }
                if (attribute.NamedArguments.Any(option => option.Key == "IncludeCancelCommand" && option.Value.Value is true))
                {
                    yield return new PropertyInfo(name + "CancelCommand", declaringType);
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

    private static bool IsBindable(IPropertySymbol property) =>
        !property.IsStatic
        && !property.IsIndexer
        && property.DeclaredAccessibility == Accessibility.Public
        && property.GetMethod is { DeclaredAccessibility: Accessibility.Public }
        && !property.Type.IsRefLikeType
        && property.Type.TypeKind is not (TypeKind.Pointer or TypeKind.FunctionPointer);

    private static void Emit(SourceProductionContext context, ModelInfo model)
    {
        if (model.UnsupportedAt is { } location)
        {
            context.ReportDiagnostic(Diagnostic.Create(s_unsupportedType, location.ToLocation(), model.TypeDisplayName));
            return;
        }

        StringBuilder readCases = new();
        StringBuilder writeCases = new();
        foreach (PropertyInfo property in model.Properties.Items)
        {
            string name = Literal(property.Name);
            string member = Identifier(property.Name);
            string receiver = $"(({property.DeclaringTypeDisplayName})_model)";
            readCases.AppendLine($$"""
                            case {{name}}:
                                value = {{receiver}}.{{member}};
                                return true;
                """);

            if (property.WritableType is { } writableType)
            {
                writeCases.AppendLine($$"""
                                case {{name}}:
                                {
                                    if (!global::Domleaf.Binding.ModelConvert.TryConvert<{{writableType}}>(value, out var converted))
                                    {
                                        return false;
                                    }

                                    {{receiver}}.{{member}} = converted;
                                    return true;
                                }
                    """);
            }
        }

        string namespaceDeclaration = model.NamespaceName.Length == 0
            ? string.Empty
            : $"namespace {model.NamespaceName};\n\n";
        string source = s_accessorTemplate.Value
            .Replace("{{Namespace}}\n", namespaceDeclaration)
            .Replace("{{Accessor}}", model.TypeName + "Accessor")
            .Replace("{{ModelType}}", model.TypeDisplayName)
            .Replace("            {{ReadCases}}\n", readCases.ToString())
            .Replace("            {{WriteCases}}\n", writeCases.ToString())
            .Replace("\r\n", "\n");
        context.AddSource(model.HintName, SourceText.From(source, Encoding.UTF8));
    }

    private static string Literal(string name) => SymbolDisplay.FormatLiteral(name, true);

    private static string Identifier(string name) =>
        SyntaxFacts.GetKeywordKind(name) == SyntaxKind.None ? name : "@" + name;

    private sealed record ModelInfo(
        string NamespaceName,
        string TypeName,
        string TypeDisplayName,
        EquatableArray<PropertyInfo> Properties,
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

    private readonly record struct PropertyInfo(string Name, string DeclaringTypeDisplayName, string? WritableType = null);

    private sealed record LocationInfo(string FilePath, TextSpan Span, LinePositionSpan LineSpan)
    {
        public static LocationInfo From(Location location) =>
            new(location.SourceTree?.FilePath ?? string.Empty, location.SourceSpan, location.GetLineSpan().Span);

        public Location ToLocation() => Location.Create(FilePath, Span, LineSpan);
    }

    private readonly struct EquatableArray<T>(ImmutableArray<T> items) : IEquatable<EquatableArray<T>>
        where T : IEquatable<T>
    {
        public ImmutableArray<T> Items => items.IsDefault ? [] : items;

        public bool Equals(EquatableArray<T> other) => Items.AsSpan().SequenceEqual(other.Items.AsSpan());

        public override bool Equals(object? obj) => obj is EquatableArray<T> other && Equals(other);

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