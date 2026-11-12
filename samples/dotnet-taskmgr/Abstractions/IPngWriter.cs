namespace Taskmgr.Abstractions;

internal interface IPngWriter
{
    byte[] Write(int width, int height, byte[] bgra);
}