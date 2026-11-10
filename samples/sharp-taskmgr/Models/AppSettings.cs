using Lavret.Binding.Models;

namespace Taskmgr.Models;

[GenerateAccessor]
internal record AppSettings(
    string Language,
    string Theme,
    int Interval,
    bool BitRates)
{
    public static AppSettings Default { get; } = new(
        "en",
        "light",
        1000,
        false);
}