namespace Lavret.Binding;

public interface IUiDispatcher
{
    bool CheckAccess();

    void Post(Action action);
}