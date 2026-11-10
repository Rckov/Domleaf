using System.Globalization;

namespace Lavret.Binding.Templates;

/// <summary>
/// Reuses a character buffer for invariant formatting; callers restore <see cref="Length"/> after nested writes.
/// </summary>
internal sealed class CharBuffer
{
    private const int InitialCapacity = 256;

    private char[] _chars = new char[InitialCapacity];
    private int _length;

    /// <summary>
    /// The number of characters in use.
    /// </summary>
    public int Length => _length;

    /// <summary>
    /// The characters from <paramref name="start"/> to the end. The span is valid until the next append.
    /// </summary>
    public ReadOnlySpan<char> AsSpan(int start) => new(_chars, start, _length - start);

    /// <summary>
    /// Gives back everything after <paramref name="length"/>.
    /// </summary>
    public void Truncate(int length) => _length = length;

    /// <summary>
    /// Appends text.
    /// </summary>
    public void Append(ReadOnlySpan<char> text)
    {
        Reserve(text.Length);
        text.CopyTo(_chars.AsSpan(_length));
        _length += text.Length;
    }

    /// <summary>
    /// Appends a number in the shortest form that reads back to the same value.
    /// </summary>
    public void Append(float value) => AppendFormatted(value);

    /// <summary>
    /// Appends the text a value shows in a page: nothing for null, <c>true</c> or <c>false</c> for booleans, and the invariant culture form of any other value.
    /// </summary>
    public void AppendDisplay(object? value)
    {
        switch (value)
        {
            case null:
                return;
            case string text:
                Append(text);
                return;
            case bool flag:
                Append(flag ? "true" : "false");
                return;
            case ISpanFormattable formattable:
                AppendFormatted(formattable);
                return;
            case IFormattable formattable:
                Append(formattable.ToString(null, CultureInfo.InvariantCulture));
                return;
            default:
                Append(value.ToString());
                return;
        }
    }

    private void AppendFormatted<T>(T value) where T : ISpanFormattable
    {
        int written;
        while (!value.TryFormat(_chars.AsSpan(_length), out written, default, CultureInfo.InvariantCulture))
        {
            Reserve(_chars.Length - _length + 1);
        }

        _length += written;
    }

    // Makes room for at least extra more characters, doubling so repeated growth stays cheap.
    private void Reserve(int extra)
    {
        if (_length + extra <= _chars.Length)
        {
            return;
        }

        Array.Resize(ref _chars, Math.Max(_chars.Length * 2, _length + extra));
    }
}