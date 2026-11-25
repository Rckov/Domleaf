using System.Text;
using System.Text.RegularExpressions;

namespace Domleaf.Handbook;

internal sealed class HandbookViewResources : IResourceProvider
{
    private static readonly Regex s_demoLink = new("""<link rel="component" href="(?<directory>\.\./Examples/[A-Za-z]+)/Demo\.html">""");
    private static readonly Regex s_demoInstance = new("""<(?<tag>demo-(?<name>[a-z]+))(?<attributes>[^>]*)></\k<tag>>""");
    private static readonly Regex s_localizedPath = new(@"^Examples/(?<key>[A-Za-z]+)/(?<language>[^/]+)/Demo\.html$");

    private readonly EmbeddedResourceProvider _embedded = new(typeof(HandbookViewResources).Assembly);

    public bool TryLoad(string path, out ReadOnlyMemory<byte> content)
    {
        Match localized = s_localizedPath.Match(path);
        if (localized.Success && HandbookLocalization.Languages.Contains(localized.Groups["language"].Value))
        {
            string source = $"Examples/{localized.Groups["key"].Value}/Demo.html";
            if (!_embedded.TryLoad(source, out content))
            {
                return false;
            }

            string html = HandbookLocalization.ComponentHtml(
                Encoding.UTF8.GetString(content.Span), localized.Groups["language"].Value);
            content = Encoding.UTF8.GetBytes(html);
            return true;
        }

        if (!_embedded.TryLoad(path, out content))
        {
            return false;
        }

        if (path is "Views/Handbook.html" or "Views/ExamplePreview.html")
        {
            string html = Encoding.UTF8.GetString(content.Span);
            html = s_demoLink.Replace(html, LocalizedLinks);
            content = Encoding.UTF8.GetBytes(s_demoInstance.Replace(html, LocalizedInstances));
        }

        return true;
    }

    private static string LocalizedLinks(Match link)
    {
        string directory = link.Groups["directory"].Value;
        return string.Join("\n", HandbookLocalization.Languages.Select(language =>
            $"""<link rel="component" href="{directory}/{language}/Demo.html">"""));
    }

    private static string LocalizedInstances(Match instance)
    {
        string name = instance.Groups["name"].Value;
        string attributes = instance.Groups["attributes"].Value;
        return string.Concat(HandbookLocalization.Languages.Select(language =>
        {
            string tag = HandbookLocalization.Tag(instance.Groups["tag"].Value, language);
            return $"""<template if="Language == '{language}'"><{tag}{attributes} data-demo="{name}"></{tag}></template>""";
        }));
    }
}