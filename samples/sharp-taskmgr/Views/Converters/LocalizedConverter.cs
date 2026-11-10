using Taskmgr.Abstractions;

namespace Taskmgr.Views.Converters;

internal class LocalizedConverter(ILocalizer strings, string prefix)
{
    public object? Convert(object? value) => strings.Get(prefix + value);
}