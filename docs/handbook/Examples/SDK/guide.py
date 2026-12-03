from dataclasses import dataclass
from domleaf import Command, Model


# sample: SelectedSample
class Roles(Model):
    SelectedSample: str = "reader"
# end sample


# sample: Files
@dataclass
class Entry(Model):
    Name: str
    Children: tuple = ()


class FilesModel(Model):
    Files = (Entry("Views", (Entry("Handbook.html"), Entry("Handbook.css"))),
             Entry("Localization", (Entry("Articles.json"), Entry("Ui.json"))),
             Entry("Program.cs"))
# end sample


# sample: RestoreName
class Project(Model):
    def __init__(self):
        self._title = "Release plan"
        self.ResetTitleCommand = Command(
            lambda parameter, event: setattr(self, "ProjectTitle", "Release plan"),
            lambda parameter: self.ProjectTitle != "Release plan")

    @property
    def ProjectTitle(self):
        return self._title

    @ProjectTitle.setter
    def ProjectTitle(self, value: str):
        self._title = value
        self.ResetTitleCommand.notify()
# end sample


def open_view(app, view):
    # sample: OpenWindow
    window = app.open_window("Views/Handbook.html", view,
                             title="Domleaf Handbook", width=1200, height=820,
                             min_width=720, min_height=480, custom_chrome=True)
    # end sample
    return window


# sample: Startup
def run_handbook(app, view):
    open_view(app, view)
    app.run()
# end sample
