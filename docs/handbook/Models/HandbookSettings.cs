namespace Domleaf.Handbook.Models;

internal record HandbookSettings(string Language = "en", string Theme = "light")
{
    internal static bool SupportsLanguage(string? value) => value is "en" or "ru" or "zh-Hans";
    internal static bool SupportsTheme(string? value) => value is "light" or "dark";
}