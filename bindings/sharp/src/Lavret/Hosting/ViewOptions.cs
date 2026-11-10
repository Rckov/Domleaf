using Lavret.Resources;

namespace Lavret.Hosting;

public sealed class ViewOptions
{
    public object? DataContext { get; init; }

    public IResourceProvider? Resources { get; init; }

    public Lavret.Components.ComponentLibrary? Components { get; init; }

    public Lavret.Binding.ValueConverters? Converters { get; init; }
}