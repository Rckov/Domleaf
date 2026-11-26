using System.Text.Json.Serialization;
using Domleaf.Handbook.Models;

namespace Domleaf.Handbook;

[JsonSourceGenerationOptions(PropertyNamingPolicy = JsonKnownNamingPolicy.CamelCase)]
[JsonSerializable(typeof(HandbookSettings))]
[JsonSerializable(typeof(Dictionary<string, string[]>), TypeInfoPropertyName = "Translations")]
[JsonSerializable(typeof(Dictionary<string, Dictionary<string, string[]>>), TypeInfoPropertyName = "DemoTranslations")]
internal partial class HandbookJsonContext : JsonSerializerContext;