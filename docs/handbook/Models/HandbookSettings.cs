namespace Domleaf.Handbook.Models;

internal record HandbookSettings(string Language = "en", string Theme = "light")
{
    internal static bool SupportsLanguage(string? value)
    {
        return value is "en" or "ru" or "zh-Hans";
    }

    internal static bool SupportsTheme(string? value)
    {
        return value is "light" or "dark";
    }
}