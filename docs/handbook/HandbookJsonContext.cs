using System.Text.Json.Serialization;

namespace Domleaf.Handbook;

[JsonSourceGenerationOptions(PropertyNamingPolicy = JsonKnownNamingPolicy.CamelCase)]
[JsonSerializable(typeof(HandbookSettings))]
[JsonSerializable(typeof(HandbookLocalization.DemoCatalog))]
internal sealed partial class HandbookJsonContext : JsonSerializerContext;