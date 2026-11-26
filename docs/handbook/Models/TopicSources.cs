namespace Domleaf.Handbook.Models;

internal record TopicSources(
    Topic Topic,
    SourceFile CSharp,
    SourceFile Cpp,
    SourceFile? Html = null,
    SourceFile? Stylesheet = null,
    string? Excerpt = null);