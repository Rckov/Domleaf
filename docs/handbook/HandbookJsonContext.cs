using System.Text.Json.Serialization;
using Domleaf.Handbook.Models;

namespace Domleaf.Handbook;

[JsonSourceGenerationOptions(PropertyNamingPolicy = JsonKnownNamingPolicy.CamelCase)]
[JsonSerializable(typeof(HandbookSettings))]
[JsonSerializable(typeof(Dictionary<string, string[]>), TypeInfoPropertyName = "Translations")]
[JsonSerializable(typeof(Dictionary<string, ApiMember[]>), TypeInfoPropertyName = "ApiGroups")]
internal partial class HandbookJsonContext : JsonSerializerContext;