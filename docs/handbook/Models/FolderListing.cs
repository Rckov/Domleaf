namespace Domleaf.Handbook.Models;

internal record FolderListing(string Path, FolderTree Tree, FileInfoSnapshot[] Entries);