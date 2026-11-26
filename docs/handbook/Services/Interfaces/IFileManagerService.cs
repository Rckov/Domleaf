using Domleaf.Handbook.Models;

namespace Domleaf.Handbook.Services.Interfaces;

internal interface IFileManagerService
{
    string? ChooseFolder(string title);
    FolderListing ReadFolder(string path, FolderTree? tree, FileInfoSnapshot? expected, CancellationToken token);
    FolderTree ToggleFolder(FolderTree tree, string path, CancellationToken token);
    string Create(string root, string directory, string name, bool folder);
    void OpenFile(string root, FileInfoSnapshot entry);
    void Recycle(string root, FileInfoSnapshot entry);
}