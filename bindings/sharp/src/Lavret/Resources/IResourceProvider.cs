namespace Lavret.Resources;

public interface IResourceProvider
{
    string? ReadText(string name);

    bool TryGet(string uri, out Resource? resource);
}