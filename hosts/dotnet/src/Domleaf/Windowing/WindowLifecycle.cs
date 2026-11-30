namespace Domleaf.Windowing;

/// <summary>Lifecycle of a window handle on its application thread.</summary>
public enum WindowLifecycle
{
    Opening, Open, ClosePending, Closed, Failed
}
