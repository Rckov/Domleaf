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

        INamedTypeSymbol? obsoleteAttribute = syntax.SemanticModel.Compilation.GetTypeByMetadataName("System.ObsoleteAttribute");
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
                        property.Type.ToDisplayString(s_propertyTypeFormat),
                        property.ContainingType.ToDisplayString(SymbolDisplayFormat.FullyQualifiedFormat),
                        canWrite));
                }
            }
        }

        properties.Sort((left, right) => StringComparer.Ordinal.Compare(left.Name, right.Name));
        string namespaceName = type.ContainingNamespace.IsGlobalNamespace
            ? string.Empty
            : type.ContainingNamespace.ToDisplayString();
        return new ModelInfo(namespaceName, type.Name, displayName, new EquatableArray<PropertyInfo>(properties.ToImmutableArray()), null);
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

            if (property.CanWrite)
            {
                writeCases.AppendLine($$"""
                                case {{name}}:
                                {
                                    if (!global::Domleaf.Binding.ModelConvert.TryConvert<{{property.TypeDisplayName}}>(value, out var converted))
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

    private readonly record struct PropertyInfo(string Name, string TypeDisplayName, string DeclaringTypeDisplayName, bool CanWrite);

    private sealed record LocationInfo(string FilePath, TextSpan Span, LinePositionSpan LineSpan)
    {
        public static LocationInfo From(Location location) =>
            new(location.SourceTree?.FilePath ?? string.Empty, location.SourceSpan, location.GetLineSpan().Span);

        public Location ToLocation() => Location.Create(FilePath, Span, LineSpan);
    }

    private readonly struct EquatableArray<T>(ImmutableArray<T> items) : IEquatable<EquatableArray<T>>
        where T : IEquatable<T>
    {
        public ImmutableArray<T> Items => items.IsDefault ? ImmutableArray<T>.Empty : items;

        public bool Equals(EquatableArray<T> other)
        {
            ImmutableArray<T> left = Items;
            ImmutableArray<T> right = other.Items;
            if (left.Length != right.Length)
            {
                return false;
            }

            for (int index = 0; index < left.Length; index++)
            {
                if (!left[index].Equals(right[index]))
                {
                    return false;
                }
            }

            return true;
        }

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