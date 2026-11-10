using System.Buffers.Binary;
using System.IO.Compression;
using Taskmgr.Abstractions;

namespace Taskmgr.Services;

internal class PngWriter : IPngWriter
{
    private static readonly byte[] s_signature = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    private readonly uint[] _crcTable = new uint[256];

    public PngWriter()
    {
        for (uint n = 0; n < 256; n++)
        {
            uint c = n;
            for (int k = 0; k < 8; k++)
            {
                c = (c & 1) != 0 ? 0xEDB88320 ^ (c >> 1) : c >> 1;
            }

            _crcTable[n] = c;
        }
    }

    public byte[] Write(int width, int height, byte[] bgra)
    {
        // Each row starts with filter byte 0, then the pixels as RGBA; GDI gives them as BGRA.
        int stride = 1 + (width * 4);
        byte[] raw = new byte[height * stride];
        for (int y = 0; y < height; y++)
        {
            int target = (y * stride) + 1;
            for (int x = 0; x < width; x++)
            {
                int i = ((y * width) + x) * 4;
                raw[target++] = bgra[i + 2];
                raw[target++] = bgra[i + 1];
                raw[target++] = bgra[i];
                raw[target++] = bgra[i + 3];
            }
        }

        MemoryStream compressed = new();
        using (ZLibStream zlib = new(compressed, CompressionLevel.Optimal, leaveOpen: true))
        {
            zlib.Write(raw);
        }

        MemoryStream png = new();
        png.Write(s_signature);
        byte[] header = new byte[13];
        BinaryPrimitives.WriteInt32BigEndian(header, width);
        BinaryPrimitives.WriteInt32BigEndian(header.AsSpan(4), height);
        header[8] = 8;
        header[9] = 6;
        WriteChunk(png, "IHDR", header);
        WriteChunk(png, "IDAT", compressed.ToArray());
        WriteChunk(png, "IEND", []);
        return png.ToArray();
    }

    private void WriteChunk(Stream stream, string type, byte[] data)
    {
        byte[] length = new byte[4];
        BinaryPrimitives.WriteInt32BigEndian(length, data.Length);
        stream.Write(length);
        byte[] name = [(byte)type[0], (byte)type[1], (byte)type[2], (byte)type[3]];
        stream.Write(name);
        stream.Write(data);
        uint crc = 0xFFFFFFFF;
        foreach (byte value in name)
        {
            crc = _crcTable[(crc ^ value) & 0xFF] ^ (crc >> 8);
        }

        foreach (byte value in data)
        {
            crc = _crcTable[(crc ^ value) & 0xFF] ^ (crc >> 8);
        }

        BinaryPrimitives.WriteUInt32BigEndian(length, crc ^ 0xFFFFFFFF);
        stream.Write(length);
    }
}