import java.util.List;
import java.util.NoSuchElementException;
import org.domleaf.*;

class Guide {
    // sample: SelectedSample
    static class Roles extends Model {
        private String selected = "reader";

        public Object read(String name) {
            if (name.equals("SelectedSample")) return selected;
            throw new NoSuchElementException(name);
        }

        public void write(String name, Object value) {
            if (!name.equals("SelectedSample")) throw new NoSuchElementException(name);
            selected = (String) value;
            changed(name);
        }
    }
    // end sample

    // sample: Files
    static class Entry extends Model {
        final String name;
        final List<Entry> children;

        Entry(String name, Entry... children) {
            this.name = name;
            this.children = List.of(children);
        }

        public Object read(String property) {
            return switch (property) {
                case "Name" -> name;
                case "Children" -> children;
                default -> throw new NoSuchElementException(property);
            };
        }
    }

    static class FilesModel extends Model {
        final List<Entry> files = List.of(
            new Entry("Views", new Entry("Handbook.html"), new Entry("Handbook.css")),
            new Entry("Localization", new Entry("Articles.json"), new Entry("Ui.json")),
            new Entry("Program.cs"));

        public Object read(String name) {
            if (name.equals("Files")) return files;
            throw new NoSuchElementException(name);
        }
    }
    // end sample

    // sample: RestoreName
    static class Project extends Model {
        private String title = "Release plan";
        private final Application app;
        Project(Application app) { this.app = app; }

        final Command reset = new Command() {
            public boolean canExecute(Object parameter) { return !title.equals("Release plan"); }
            public void execute(Object parameter, DomEvent event) { write("ProjectTitle", "Release plan"); }
        };

        public Object read(String name) {
            return switch (name) {
                case "ProjectTitle" -> title;
                case "ResetTitleCommand" -> reset;
                default -> throw new NoSuchElementException(name);
            };
        }

        public void write(String name, Object value) {
            if (!name.equals("ProjectTitle")) throw new NoSuchElementException(name);
            title = (String) value;
            changed(name);
            app.changed(reset, "");
        }
    }
    // end sample

    static Window openView(Application app, Model view) {
        // sample: OpenWindow
        var options = new Window.Options();
        options.title = "Domleaf Handbook";
        options.width = 1200;
        options.height = 820;
        options.minWidth = 720;
        options.minHeight = 480;
        options.customChrome = true;
        var window = app.openWindow("Views/Handbook.html", view, options);
        // end sample
        return window;
    }

    // sample: Question
    static Operation<Dialogs.Choice> ask(Window window, String question) {
        return window.dialogs().showMessage(
                "Domleaf Handbook", question, Dialogs.Buttons.YES_NO_CANCEL, Dialogs.Choice.NO);
    }
    // end sample

    // sample: Startup
    static void runHandbook(Model view) throws java.io.IOException {
        var resources = Application.classpath(Guide.class.getClassLoader());
        try (var app = Application.fromPackage(resources)) {
            openView(app, view);
            app.run();
        }
    }
    // end sample
}
