using System.Windows.Input;

namespace Domleaf;

/// <summary>A command that can inspect the DOM event during synchronous event delivery.</summary>
public interface IEventCommand : ICommand
{
    /// <summary>Executes with the same payload as <see cref="DomEvent.Parameter"/>.
    /// DOM access and cancellation are valid only until the handler returns.</summary>
    void Execute(object? parameter, DomEvent e);
}