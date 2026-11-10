namespace Lavret.Resources;

public enum ResourceKind
{
    AuthorStyleSheet,
    RasterImage,
    SvgDocument,
    Font,
}

public sealed class Resource(string uri, string mediaType, ResourceKind kind, ReadOnlyMemory<byte> content)
{
    public string Uri { get; } = uri;

    public string MediaType { get; } = mediaType;

    public ResourceKind Kind { get; } = kind;

    public ReadOnlyMemory<byte> Content { get; } = content;
}