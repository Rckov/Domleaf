using System.Runtime.InteropServices;
using Domleaf.Handbook.Services.Interfaces;

namespace Domleaf.Handbook.Services;

internal partial class ClipboardService : IClipboardService
{
    private const uint Moveable = 0x0002;
    private const uint UnicodeText = 13;

    public bool TryCopy(string text)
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

        bool transferred = false;
        try
        {
            transferred = WriteText(memory, text) && TransferToClipboard(owner, memory);
            return transferred;
        }
        finally
        {
            if (!transferred)
            {
                GlobalFree(memory);
            }
        }
    }

    private static unsafe bool WriteText(nint memory, string text)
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
            return true;
        }
        finally
        {
            GlobalUnlock(memory);
        }
    }

    private static bool TransferToClipboard(nint owner, nint memory)
    {
        if (OpenClipboard(owner) == 0)
        {
            return false;
        }

        try
        {
            return EmptyClipboard() != 0 && SetClipboardData(UnicodeText, memory) != 0;
        }
        finally
        {
            CloseClipboard();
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