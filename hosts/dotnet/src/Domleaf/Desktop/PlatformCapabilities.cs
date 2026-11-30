namespace Domleaf.Desktop;

public enum PlatformCapability : uint
{
    OpenFile = 0, OpenFiles = 1, OpenFolder = 2, OpenFolders = 3, SaveFile = 4,
    MessageDialog = 5, ReadStorage = 6, WriteStorage = 7, OpenUri = 8,
    OpenItem = 9, RevealItem = 10, ClipboardText = 11, Theme = 12, ReducedMotion = 13,
}

/// <summary>Availability at query time. The platform can change before a subsequent operation.</summary>
public sealed class PlatformCapabilities
{
    private readonly ulong _available;

    internal PlatformCapabilities(ulong available, bool canDisableOverwriteConfirmation)
    {
        _available = available;
        CanDisableOverwriteConfirmation = canDisableOverwriteConfirmation;
    }

    public bool CanDisableOverwriteConfirmation { get; }

    public bool IsAvailable(PlatformCapability capability)
    {
        if (!Enum.IsDefined(capability)) throw new ArgumentOutOfRangeException(nameof(capability));
        return (_available & (1UL << (int)capability)) != 0;
    }
}
