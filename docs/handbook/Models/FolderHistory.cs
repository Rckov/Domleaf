namespace Domleaf.Handbook.Models;

internal enum FolderMove
{
    Open,
    Address,
    ChooseRoot,
    Back,
    Forward,
    Refresh
}

internal class FolderHistory
{
    internal Stack<string> Back { get; } = new();
    internal Stack<string> Forward { get; } = new();

    internal Stack<string>? For(FolderMove move) => move switch
    {
        FolderMove.Back => Back,
        FolderMove.Forward => Forward,
        _ => null
    };

    internal void Visit(FolderMove move, string from, string to, bool newRoot)
    {
        if (newRoot)
        {
            Back.Clear();
            Forward.Clear();
        }
        else if (move == FolderMove.Back)
        {
            Back.Pop();
            Forward.Push(from);
        }
        else if (move == FolderMove.Forward)
        {
            Forward.Pop();
            Back.Push(from);
        }
        else if (move is FolderMove.Open or FolderMove.Address && !string.Equals(from, to, StringComparison.OrdinalIgnoreCase))
        {
            Back.Push(from);
            Forward.Clear();
        }
    }
}