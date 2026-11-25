using System.Runtime.InteropServices;

namespace Domleaf.Handbook;

internal static partial class ClipboardText
{
    private const uint Moveable = 0x0002;
    private const uint UnicodeText = 13;

    internal static unsafe bool TryCopy(string text)
    {
        nint owner = GetActiveWindow();
        if (owner == 0)
        {
            return false;
        }

        nuint bytes = ((nuint)text.Length + 1) * sizeof(char);
        nint memory = GlobalAlloc(Moveable, bytes);
        if (memory == 0)
        {
            return false;
        }

        try
        {
            char* buffer = (char*)GlobalLock(memory);
            if (buffer == null)
            {
                return false;
            }

            try
            {
                text.AsSpan().CopyTo(new Span<char>(buffer, text.Length));
                buffer[text.Length] = '\0';
            }
            finally
            {
                GlobalUnlock(memory);
            }

            if (OpenClipboard(owner) == 0)
            {
                return false;
            }

            try
            {
                if (EmptyClipboard() == 0 || SetClipboardData(UnicodeText, memory) == 0)
                {
                    return false;
                }

                memory = 0;
                return true;
            }
            finally
            {
                CloseClipboard();
            }
        }
        finally
        {
            if (memory != 0)
            {
                GlobalFree(memory);
            }
        }
    }

    [LibraryImport("user32.dll")]
    private static partial nint GetActiveWindow();

    [LibraryImport("user32.dll")]
    private static partial int OpenClipboard(nint owner);

    [LibraryImport("user32.dll")]
    private static partial int EmptyClipboard();

    [LibraryImport("user32.dll")]
    private static partial nint SetClipboardData(uint format, nint data);

    [LibraryImport("user32.dll")]
    private static partial int CloseClipboard();

    [LibraryImport("kernel32.dll")]
    private static partial nint GlobalAlloc(uint flags, nuint bytes);

    [LibraryImport("kernel32.dll")]
    private static partial nint GlobalLock(nint memory);

    [LibraryImport("kernel32.dll")]
    private static partial int GlobalUnlock(nint memory);

    [LibraryImport("kernel32.dll")]
    private static partial nint GlobalFree(nint memory);
}