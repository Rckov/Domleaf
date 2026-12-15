using Domleaf.Binding;
using Domleaf.Handbook.Localization;

namespace Domleaf.Handbook.Models;

[BindableModel]
internal record ArticleSection(string Key, string Heading, string Text, SourceFile? Source)
{
    public bool HasSource => Source is not null;
}

internal static class ArticleGuide
{
    internal static ArticleSection[] Create(string key, UiText ui, string sdk)
    {
        ArticleSection Section(string name, SourceFile? source = null) => new(name, ui[$"{key}.{name}.Heading"], ui[$"{key}.{name}.Text"], source);

        return key switch
        {
            "markup" => Array.ConvertAll<string, ArticleSection>(
                ["values", "input", "events", "focus", "condition", "repeat", "selection", "tree", "virtual", "component"],
                name => Section(name, name is "selection" or "tree" ? SourceFile.Excerpt("Views/Handbook.html", name) : SourceFile.Excerpt("Examples/Markup.html", name))),
            "first" =>
            [
                Section("host", SourceFile.ForSdk(sdk, "Startup")),
                Section("window", SourceFile.ForSdk(sdk, "OpenWindow")),
                Section("model"),
                Section("question", SourceFile.ForSdk(sdk, "Question")),
                Section("notice", SourceFile.Excerpt("Views/Handbook.html", "Notice")),
                Section("folder")
            ],
            "binding" => [Section("context", SourceFile.Excerpt("Views/Handbook.html", "Binding")), Section("edit")],
            "commands" => [Section("button", SourceFile.Excerpt("Views/Handbook.html", "Command")), Section("action", SourceFile.ForSdk(sdk, "RestoreName"))],
            _ => throw new ArgumentOutOfRangeException(nameof(key), key, "Unknown Handbook chapter.")
        };
    }
}