namespace Domleaf.Resources;

/// <summary>
/// Supplies page markup, stylesheets, images and fonts on the application thread.
/// </summary>
public interface IResourceProvider
{
    /// <summary>
    /// Receives a provider-relative path such as <c>Views/Theme.css</c>. Return false for a missing
    /// resource or true with its bytes, including a valid empty file. Keep the returned memory stable
    /// until the engine copies it. A thrown exception produces a resource diagnostic.
    /// </summary>
    /// <param name="path">Provider-relative resource path.</param>
    /// <param name="content">Receives the resource bytes, including an empty sequence for an empty resource.</param>
    /// <returns>True if the resource exists, including when its length is zero.</returns>
    bool TryLoad(string path, out ReadOnlyMemory<byte> content);
}
