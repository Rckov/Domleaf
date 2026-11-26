namespace Domleaf.Handbook.Services.Interfaces;

internal interface IClipboardService
{
    bool TryCopy(string text);
}