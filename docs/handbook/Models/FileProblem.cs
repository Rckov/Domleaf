using System.ComponentModel;
using System.Runtime.InteropServices;

namespace Domleaf.Handbook.Models;

internal class FileProblem(string key) : IOException(key)
{
    internal string Key { get; } = key;

    internal static string? GetMessageKey(Exception error)
    {
        int code = error is Win32Exception native ? native.NativeErrorCode : error.HResult & 0xffff;
        return error switch
        {
            FileProblem problem => problem.Key,
            FileNotFoundException or DirectoryNotFoundException => "FileErrorMissing",
            UnauthorizedAccessException => "FileErrorAccess",
            ArgumentException or NotSupportedException => "FileErrorPath",
            IOException or Win32Exception or COMException => code switch
            {
                80 or 183 => "FileErrorExists",
                5 => "FileErrorAccess",
                _ => "FileErrorSystem"
            },
            _ => null
        };
    }
}