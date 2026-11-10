namespace Lavret.Resources;

/// <summary>
/// Supplies pages, stylesheets, images and fonts by their path under <c>memory:/</c>.
/// </summary>
public interface IResourceProvider
{
    /// <summary>
    /// Loads a resource such as <c>Views/Theme.css</c>; returns false when it does not exist.
    /// </summary>
    bool TryLoad(string path, out ReadOnlyMemory<byte> content);
}