using System.ComponentModel;
using System.Runtime.InteropServices;
using Taskmgr.Abstractions;
using Taskmgr.Models;
using Taskmgr.Models.Processes;
using Taskmgr.Services.Native;

namespace Taskmgr.Services;

internal unsafe class ProcessIcons : IProcessIcons
{
    private const uint SmallIcon = 0x101;
    private const uint UseAttributes = 0x10;
    private const uint NormalFile = 0x80;

    private readonly IPngWriter _png;
    private readonly TaskmgrResources _resources;
    private readonly Dictionary<string, string> _byPath = new(StringComparer.OrdinalIgnoreCase);
    private string? _generic;

    public ProcessIcons(IPngWriter png, TaskmgrResources resources, ISnapshotLoop loop)
    {
        _png = png;
        _resources = resources;
        loop.Updated += Forget;
    }

    public string Find(string? path)
    {
        if (path is null)
        {
            return Generic();
        }

        if (!_byPath.TryGetValue(path, out string? icon))
        {
            icon = Read(path, 0, SmallIcon) ?? Generic();
            _byPath[path] = icon;
        }

        return icon;
    }

    // An icon lives while a process runs from its file.
    private void Forget(Snapshot snapshot)
    {
        HashSet<string> running = new(StringComparer.OrdinalIgnoreCase);
        foreach (ProcessReading process in snapshot.Processes)
        {
            if (process.Path is not null)
            {
                running.Add(process.Path);
            }
        }

        foreach ((string path, string icon) in _byPath.ToArray())
        {
            if (running.Contains(path))
            {
                continue;
            }

            _byPath.Remove(path);
            if (icon != _generic)
            {
                _resources.RemovePng(icon);
            }
        }
    }

    // Like Windows, a process whose file cannot be read gets the icon of a plain program.
    private string Generic() => _generic ??= Read(".exe", NormalFile, SmallIcon | UseAttributes)!;

    private string? Read(string path, uint attributes, uint flags)
    {
        ShellFileInfo info = default;
        NativeMethods.GetFileInfo(
            path,
            attributes,
            ref info,
            (uint)sizeof(ShellFileInfo),
            flags);
        if (info.Icon == 0)
        {
            return null;
        }

        try
        {
            if (!NativeMethods.GetIconInfo(info.Icon, out IconInfo icon))
            {
                throw new Win32Exception(Marshal.GetLastPInvokeError());
            }

            try
            {
                return Encode(icon);
            }
            finally
            {
                NativeMethods.DeleteObject(icon.Color);
                NativeMethods.DeleteObject(icon.Mask);
            }
        }
        finally
        {
            NativeMethods.DestroyIcon(info.Icon);
        }
    }

    private string Encode(IconInfo icon)
    {
        NativeMethods.GetBitmapObject(icon.Color, sizeof(BitmapObject), out BitmapObject bitmap);
        int width = bitmap.Width;
        int height = bitmap.Height;
        nint dc = NativeMethods.GetDC(0);
        try
        {
            byte[] pixels = Pixels(dc, icon.Color, width, height);
            if (!HasAlpha(pixels))
            {
                ApplyMask(pixels, Pixels(dc, icon.Mask, width, height));
            }

            return _resources.AddPng(_png.Write(width, height, pixels));
        }
        finally
        {
            NativeMethods.ReleaseDC(0, dc);
        }
    }

    private byte[] Pixels(nint dc, nint bitmap, int width, int height)
    {
        BitmapHeader header = new()
        {
            Size = (uint)sizeof(BitmapHeader),
            Width = width,
            Height = -height,
            Planes = 1,
            BitCount = 32,
        };
        byte[] pixels = new byte[width * height * 4];
        fixed (byte* pointer = pixels)
        {
            NativeMethods.GetDIBits(
                dc,
                bitmap,
                0,
                (uint)height,
                pointer,
                ref header,
                0);
        }

        return pixels;
    }

    private bool HasAlpha(byte[] pixels)
    {
        for (int i = 3; i < pixels.Length; i += 4)
        {
            if (pixels[i] != 0)
            {
                return true;
            }
        }

        return false;
    }

    // Old icons have no alpha channel: a black mask pixel is opaque and a white one is transparent.
    private void ApplyMask(byte[] pixels, byte[] mask)
    {
        for (int i = 0; i < pixels.Length; i += 4)
        {
            pixels[i + 3] = mask[i] == 0 ? (byte)255 : (byte)0;
        }
    }
}