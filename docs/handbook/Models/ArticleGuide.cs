using Domleaf.Binding;
using Domleaf.Handbook.Localization;

namespace Domleaf.Handbook.Models;

[BindableModel]
internal record ArticleSection(string Key, string Heading, string Text, SourceFile? File)
{
    public bool HasCode => File is not null;
}

internal static class ArticleGuide
{
    internal static ArticleSection[] Create(string key, UiText ui, bool csharp)
    {
        string host = csharp ? "Program.cs" : "main.cpp";
        string language = csharp ? "cs" : "cpp";
        string sdk = csharp ? "CSharp" : "Cpp";

        ArticleSection Section(string name, SourceFile? file = null, bool sdkSpecific = false)
        {
            string prefix = $"{key}.{name}";
            string text = ui[$"{prefix}.{(sdkSpecific ? sdk : "Text")}"];
            return new(name, ui[$"{prefix}.Heading"], text, file);
        }

        return key switch
        {
            "first" =>
            [
                Section("project", sdkSpecific: true),
                Section("launch", new("PowerShell", csharp ? "dotnet run -c Release" : """
                    cmake -S . -B build -G Ninja -DCMAKE_BUILD_TYPE=Release
                    cmake --build build
                    .\build\FirstWindow.exe
                    """, "text")),
                Section("change", new("Views/MainView.html", "<h1>My workspace</h1>", "html"), sdkSpecific: true)
            ],
            "windows" =>
            [
                Section("window", new(host, HandbookResources.Source($"Starter/{language}/{host}"), language)),
                Section("size", sdkSpecific: true),
                Section("loop", sdkSpecific: true)
            ],
            "views" =>
            [
                Section("page", new("Views/MainView.html", HandbookResources.Source("Starter/shared/Views/MainView.html"), "html")),
                Section("style", new("Views/MainView.css", HandbookResources.Source("Starter/shared/Views/MainView.css"), "css")),
                Section("resource", csharp
                    ? new("FirstWindow.csproj", """
                        <EmbeddedResource Include="Views/*.html;Views/*.css"
                                          LogicalName="Views/%(Filename)%(Extension)" />
                        """, "html")
                    : new("views.rc", HandbookResources.Source("Starter/cpp/views.rc"), "text"), sdkSpecific: true)
            ],
            "binding" =>
            [
                Section("view", new("Views/MainView.html", """
                    <label for="title">Project name</label>
                    <input id="title" type="text" bind:value="Title">
                    <h1>{Title}</h1>
                    """, "html")),
                Section("model", csharp
                    ? new("ProjectModel.cs", CSharpProjectModel, "cs")
                    : new("ProjectModel.hpp", CppProjectModel, "cpp"), sdkSpecific: true),
                Section("connect", new(host, csharp
                    ? "DataContext = new ProjectModel(),"
                    : ".data_context = std::make_shared<ProjectModel>(app),", language), sdkSpecific: true)
            ],
            "commands" =>
            [
                Section("button", new("Views/MainView.html", """
                    <button on:click="ResetTitle">Restore name</button>
                    """, "html")),
                Section("action", csharp ? new("ProjectModel.cs", """
                    public Action ResetTitle { get; }

                    public ProjectModel()
                    {
                        ResetTitle = () => Title = "My project";
                    }
                    """, "cs") : new("ProjectModel.hpp", """
                    auto title = define_property<std::string>("Title", "My project");
                    define_command("ResetTitle", [title](const domleaf::Value&) {
                        title.set("My project");
                    });
                    """, "cpp"), sdkSpecific: true),
                Section("result")
            ],
            "diagnostics" =>
            [
                Section("messages", new(host, csharp ? """
                    app.DiagnosticReported += (_, diagnostic) =>
                        System.Diagnostics.Trace.WriteLine(diagnostic);
                    """ : """
                    auto subscription = app.on_diagnostic([](const domleaf::Diagnostic& diagnostic) {
                        std::cerr << static_cast<unsigned>(diagnostic.code) << ": "
                                  << diagnostic.message << ' '
                                  << diagnostic.resource_uri.value_or("") << '\n';
                    });
                    """, language), sdkSpecific: true),
                Section("resource", sdkSpecific: true),
                Section("property", sdkSpecific: true)
            ],
            _ => throw new ArgumentOutOfRangeException(nameof(key), key, "Unknown Handbook chapter.")
        };
    }

    private const string CSharpProjectModel = """
        using System.ComponentModel;
        using Domleaf.Binding;

        [BindableModel]
        internal class ProjectModel : INotifyPropertyChanged
        {
            public event PropertyChangedEventHandler? PropertyChanged;

            public string Title
            {
                get;
                set
                {
                    if (field != value)
                    {
                        field = value;
                        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(Title)));
                    }
                }
            } = "My project";
        }
        """;

    private const string CppProjectModel = """
        #pragma once
        #include <domleaf/observable_model.hpp>

        class ProjectModel : public domleaf::ObservableModel {
        public:
            explicit ProjectModel(domleaf::Application& app) : ObservableModel(app) {
                define_property<std::string>("Title", "My project");
            }
        };
        """;
}