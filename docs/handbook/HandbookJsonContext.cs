using System.Text.Json.Serialization;

namespace Domleaf.Handbook;

[JsonSourceGenerationOptions(PropertyNamingPolicy = JsonKnownNamingPolicy.CamelCase)]
[JsonSerializable(typeof(HandbookSettings))]
[JsonSerializable(typeof(Dictionary<string, Dictionary<string, string[]>>), TypeInfoPropertyName = "DemoTranslations")]
internal sealed partial class HandbookJsonContext : JsonSerializerContext;