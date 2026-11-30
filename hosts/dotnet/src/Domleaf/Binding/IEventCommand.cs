using Domleaf.Dom;
using System.Windows.Input;

namespace Domleaf.Binding;

/// <summary>
/// A command that can inspect the DOM event during synchronous event delivery.
/// </summary>
public interface IEventCommand : ICommand
{
    /// <summary>
    /// Executes with the same payload as <see cref="DomEvent.Parameter"/>.
    /// DOM access and cancellation are valid only until the handler returns.
    /// </summary>
    /// <param name="parameter">Argument supplied by the command binding.</param>
    /// <param name="e">Event being handled on the UI thread.</param>
    void Execute(object? parameter, DomEvent e);
}
