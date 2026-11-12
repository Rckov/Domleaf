namespace Domleaf;

/// <summary>
/// Supplies the files of the pages: markup, stylesheets, images and fonts.
/// </summary>
public interface IResourceProvider
{
    /// <summary>
    /// Loads a file by its path, such as <c>Views/Theme.css</c>; returns false when there is none.
    /// </summary>
    bool TryLoad(string path, out ReadOnlyMemory<byte> content);
}