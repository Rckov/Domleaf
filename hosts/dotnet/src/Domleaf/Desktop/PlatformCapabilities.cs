namespace Domleaf.Desktop;

/// <summary>
/// A service or preference that the application can query for availability.
/// </summary>
public enum PlatformCapability : uint
{
    /// <summary>
    /// Choose a single file.
    /// </summary>
    OpenFile = 0,

    /// <summary>
    /// Choose multiple files.
    /// </summary>
    OpenFiles = 1,

    /// <summary>
    /// Choose a single folder.
    /// </summary>
    OpenFolder = 2,

    /// <summary>
    /// Choose multiple folders.
    /// </summary>
    OpenFolders = 3,

    /// <summary>
    /// Choose a file destination.
    /// </summary>
    SaveFile = 4,

    /// <summary>
    /// Show a window-owned message.
    /// </summary>
    MessageDialog = 5,

    /// <summary>
    /// Open a selected file for reading.
    /// </summary>
    ReadStorage = 6,

    /// <summary>
    /// Open a selected file for writing.
    /// </summary>
    WriteStorage = 7,

    /// <summary>
    /// Launch a URI in its registered handler.
    /// </summary>
    OpenUri = 8,

    /// <summary>
    /// Open a selected item with its registered handler.
    /// </summary>
    OpenItem = 9,

    /// <summary>
    /// Show an item in its file manager.
    /// </summary>
    RevealItem = 10,

    /// <summary>
    /// Read or replace plain text on the clipboard.
    /// </summary>
    ClipboardText = 11,

    /// <summary>
    /// Read the platform color scheme.
    /// </summary>
    Theme = 12,

    /// <summary>
    /// Read the platform preference for reduced motion.
    /// </summary>
    ReducedMotion = 13,
}

/// <summary>
/// Availability at query time. The platform can change before a subsequent operation.
/// </summary>
public sealed class PlatformCapabilities
{
    private readonly ulong _available;

    internal PlatformCapabilities(ulong available, bool canDisableOverwriteConfirmation)
    {
        _available = available;
        CanDisableOverwriteConfirmation = canDisableOverwriteConfirmation;
    }

    /// <summary>
    /// Whether the save picker can omit its overwrite prompt.
    /// </summary>
    public bool CanDisableOverwriteConfirmation
    {
        get;
    }

    /// <summary>
    /// Checks the availability recorded in this snapshot.
    /// </summary>
    /// <param name="capability">Service or preference to look up.</param>
    /// <returns>True if the service was available when the snapshot was taken.</returns>
    /// <exception cref="ArgumentOutOfRangeException">The capability is undefined.</exception>
    public bool IsAvailable(PlatformCapability capability)
    {
        if (!Enum.IsDefined(capability))
        {
            throw new ArgumentOutOfRangeException(nameof(capability));
        }

        return (_available & (1UL << (int)capability)) != 0;
    }
}