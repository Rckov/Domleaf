using System.Runtime.InteropServices;

namespace Taskmgr.Services.Native;

[StructLayout(LayoutKind.Sequential)]
internal struct IoCounters
{
    public ulong ReadOperations;
    public ulong WriteOperations;
    public ulong OtherOperations;
    public ulong ReadTransferCount;
    public ulong WriteTransferCount;
    public ulong OtherTransferCount;
}

[StructLayout(LayoutKind.Sequential)]
internal struct CounterValue
{
    public uint Status;
    public double Number;
}

[StructLayout(LayoutKind.Sequential)]
internal struct CounterItem
{
    public nint Name;
    public CounterValue Value;
}

[StructLayout(LayoutKind.Sequential)]
internal struct WtsProcess
{
    public uint SessionId;
    public uint Pid;
    public nint Name;
    public nint UserSid;
}

[StructLayout(LayoutKind.Sequential)]
internal struct WtsSession
{
    public int Id;
    public nint Station;
    public int State;
}

[StructLayout(LayoutKind.Sequential)]
internal struct ServiceStatus
{
    public uint Type;
    public uint State;
    public uint Controls;
    public uint Win32ExitCode;
    public uint ServiceExitCode;
    public uint Checkpoint;
    public uint WaitHint;
}

[StructLayout(LayoutKind.Sequential)]
internal struct ServiceProcessStatus
{
    public uint Type;
    public uint State;
    public uint Controls;
    public uint Win32ExitCode;
    public uint ServiceExitCode;
    public uint Checkpoint;
    public uint WaitHint;
    public uint Pid;
    public uint Flags;
}

[StructLayout(LayoutKind.Sequential)]
internal struct ServiceEntry
{
    public nint Name;
    public nint DisplayName;
    public ServiceProcessStatus Status;
}

[StructLayout(LayoutKind.Sequential)]
internal struct MemoryStatus
{
    public uint Length;
    public uint MemoryLoad;
    public ulong TotalPhysical;
    public ulong AvailablePhysical;
    public ulong TotalPageFile;
    public ulong AvailablePageFile;
    public ulong TotalVirtual;
    public ulong AvailableVirtual;
    public ulong AvailableExtendedVirtual;
}

[StructLayout(LayoutKind.Sequential)]
internal struct PerformanceInfo
{
    public uint Size;
    public nuint CommitTotal;
    public nuint CommitLimit;
    public nuint CommitPeak;
    public nuint PhysicalTotal;
    public nuint PhysicalAvailable;
    public nuint SystemCache;
    public nuint KernelTotal;
    public nuint KernelPaged;
    public nuint KernelNonPaged;
    public nuint PageSize;
    public uint HandleCount;
    public uint ProcessCount;
    public uint ThreadCount;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct ShellFileInfo
{
    public nint Icon;
    public int IconIndex;
    public uint Attributes;
    public fixed char DisplayName[260];
    public fixed char TypeName[80];
}

[StructLayout(LayoutKind.Sequential)]
internal struct IconInfo
{
    public int IsIcon;
    public uint HotspotX;
    public uint HotspotY;
    public nint Mask;
    public nint Color;
}

[StructLayout(LayoutKind.Sequential)]
internal struct BitmapHeader
{
    public uint Size;
    public int Width;
    public int Height;
    public ushort Planes;
    public ushort BitCount;
    public uint Compression;
    public uint ImageSize;
    public int XPixelsPerMeter;
    public int YPixelsPerMeter;
    public uint ColorsUsed;
    public uint ColorsImportant;
}

[StructLayout(LayoutKind.Sequential)]
internal struct BitmapObject
{
    public int Type;
    public int Width;
    public int Height;
    public int WidthBytes;
    public ushort Planes;
    public ushort BitsPixel;
    public nint Bits;
}