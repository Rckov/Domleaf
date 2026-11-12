using System.ComponentModel;
using System.Globalization;
using System.Text.Json;
using Taskmgr.Abstractions;
using Taskmgr.Models;

namespace Taskmgr.Localization;

internal class Localizer : ILocalizer
{
    private const string English = "en";

    private readonly string[] _codes = [English, "ru", "zh-CN"];
    private readonly Dictionary<string, string> _english;
    private Dictionary<string, string> _texts;

    public Localizer(AppSettings settings)
    {
        _english = Read(English);
        _texts = _english;
        Load(settings.Language);
    }

    public event PropertyChangedEventHandler? PropertyChanged;

    public CultureInfo Culture { get; private set; } = CultureInfo.InvariantCulture;

    public void Load(string code)
    {
        if (Array.IndexOf(_codes, code) < 0)
        {
            throw new ArgumentException($"The language '{code}' is not supported.", nameof(code));
        }

        Culture = CultureInfo.GetCultureInfo(code);
        _texts = code == English ? _english : Verify(code, Read(code));
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(string.Empty));
    }

    public string Get(string key) => _texts[key];

    public string Format(string key, params object[] arguments) => string.Format(Culture, _texts[key], arguments);

    public string Describe(Exception exception) => exception switch
    {
        UnauthorizedAccessException => _texts["ErrorDenied"],
        InvalidOperationException => _texts["ErrorGone"],
        TimeoutException => _texts["ErrorTimeout"],
        _ => exception.Message,
    };

    public bool TryGet(string name, out object? value)
    {
        value = _texts[name];
        return true;
    }

    public bool TrySet(string name, object? value) => false;

    private Dictionary<string, string> Read(string code)
    {
        using Stream stream = typeof(Localizer).Assembly.GetManifestResourceStream($"Languages/{code}.json")!;
        using JsonDocument document = JsonDocument.Parse(stream);
        Dictionary<string, string> texts = new(StringComparer.Ordinal);
        foreach (JsonProperty property in document.RootElement.EnumerateObject())
        {
            texts[property.Name] = property.Value.GetString()!;
        }

        return texts;
    }

    private Dictionary<string, string> Verify(string code, Dictionary<string, string> texts)
    {
        foreach (string key in _english.Keys)
        {
            if (!texts.ContainsKey(key))
            {
                throw new InvalidDataException($"The language '{code}' has no text for '{key}'.");
            }
        }

        return texts;
    }
}