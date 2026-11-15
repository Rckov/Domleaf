namespace Domleaf;

[Flags]
public enum EventModifiers : uint
{
    None = 0,
    Shift = 1,
    Control = 2,
    Alt = 4,
    Meta = 8,
    CapsLock = 16,
    NumLock = 32,
    AltGraph = 64,
}