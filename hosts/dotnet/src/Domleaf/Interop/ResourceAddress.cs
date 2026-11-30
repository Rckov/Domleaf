namespace Domleaf.Interop;

/// <summary>
/// Maps resource provider paths to the URIs pages and the engine refer to them by.
/// </summary>
internal static class ResourceAddress
{
    private const string Scheme = "memory:";

    public static string For(string path)
    {
        return Scheme + "/" + string.Join('/', path.Split('/').Select(Uri.EscapeDataString));
    }

    /// <exception cref="InvalidOperationException">The URI does not name a resource of the provider.</exception>
    public static string PathOf(string uri)
    {
        return uri.StartsWith(Scheme, StringComparison.Ordinal)
        ? Uri.UnescapeDataString(new Uri(uri, UriKind.Absolute).AbsolutePath.TrimStart('/'))
        : throw new InvalidOperationException($"Resource '{uri}' is not a {Scheme} URI.");
    }
}