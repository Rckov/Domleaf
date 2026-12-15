using CommunityToolkit.Mvvm.Input;
using Domleaf.Dialogs;
using Domleaf.Handbook.Services;
using Domleaf.Handbook.ViewModels;
using Domleaf.Handbook.Views;
using Domleaf.Windowing;

namespace Domleaf.Handbook;

internal sealed class Program
{
    private readonly Window _window;
    private readonly HandbookView _view;

    [STAThread]
    private static void Main()
    {
        #region Startup

        using Application application = new();
        _ = new Program(application);
        application.Run();

        #endregion
    }

    private Program(Application application)
    {
        SettingsService settingsService = new(Path.Combine(AppContext.BaseDirectory, "settings.json"));
        SettingsViewModel settings = new(settingsService);
        settings.ReducedMotion = application.Preferences.Current.ReducedMotion != false;
        application.Preferences.Changed += (_, preferences) =>
        {
            settings.ReducedMotion = preferences.ReducedMotion != false;
        };
        HandbookViewModel handbook = new(settings);
        _view = new(handbook, new AsyncRelayCommand(ShowQuestionAsync));

        #region OpenWindow

        _window = application.OpenWindow(new WindowOptions
        {
            Page = "Views/Handbook.html",
            Title = "Domleaf Handbook",
            Chrome = WindowChrome.Custom,
            ClientSize = new(1200, 820),
            MinClientSize = new(720, 480),
            DataContext = _view
        });

        #endregion

        application.AddComponent("code-pane", _ => new CodePane(_window.Clipboard));

        handbook.PageChanged += OnPageChanged;
        _window.Closed += (_, _) => _view.ShowQuestionCommand.Cancel();
    }

    private async Task ShowQuestionAsync(CancellationToken cancellationToken)
    {
        try
        {
            string question = _view.Settings.Ui["NoticeQuestion"];
            #region Question
            MessageResult answer = await _window.Dialogs.ShowMessageAsync(new MessageOptions
            {
                Title = "Domleaf Handbook",
                Text = question,
                Buttons = MessageButtons.YesNoCancel,
                DefaultButton = MessageResult.No
            }, cancellationToken);
            #endregion

            if (answer == MessageResult.Yes && !cancellationToken.IsCancellationRequested)
            {
                _view.Model.NoticeVisible = true;
                await Task.Delay(TimeSpan.FromSeconds(3), cancellationToken);
            }
        }
        catch (OperationCanceledException)
        {
            // Navigation, owner closure and shutdown end the example.
        }
        catch (DomleafException error)
        {
            _view.Model.Problem = error.Message;
        }
        finally
        {
            _view.Model.NoticeVisible = false;
        }
    }

    private async void OnPageChanged()
    {
        _view.ShowQuestionCommand.Cancel();
        await _view.PositionArticleAsync(_window);
    }
}