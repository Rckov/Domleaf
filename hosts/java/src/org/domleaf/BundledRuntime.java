package org.domleaf;

import static java.nio.file.LinkOption.NOFOLLOW_LINKS;
import static java.nio.file.StandardOpenOption.*;

import java.io.*;
import java.net.*;
import java.nio.channels.FileChannel;
import java.nio.file.*;
import java.nio.file.attribute.*;
import java.security.*;
import java.util.*;
import java.util.jar.JarFile;
import java.util.zip.ZipEntry;

/** Loads only the runtime shipped alongside Application in the same local JAR. */
final class BundledRuntime {
    static final String ENTRY = "native/win-x64/Domleaf.dll";

    private BundledRuntime() {}

    static Path locate() throws IOException {
        if (!System.getProperty("os.name").startsWith("Windows")
                || !"amd64".equalsIgnoreCase(System.getProperty("os.arch")))
            throw new IOException("The bundled Domleaf runtime requires a Windows x64 process.");
        var source = Application.class.getProtectionDomain().getCodeSource();
        var location = source == null ? null : source.getLocation();
        if (location == null || !"file".equals(location.getProtocol()) || !location.getHost().isEmpty())
            throw new IOException("No local Domleaf JAR. Pass an explicit DLL path.");
        Path jar;
        try {
            jar = Path.of(location.toURI());
        } catch (URISyntaxException | IllegalArgumentException error) {
            throw new IOException("Invalid Domleaf JAR location.", error);
        }
        if (!jar.isAbsolute() || jar.toString().startsWith("\\\\")
                || !Files.readAttributes(jar, BasicFileAttributes.class).isRegularFile())
            throw new IOException("Expected an installed Domleaf JAR. Pass an explicit DLL path.");
        jar = jar.toRealPath();
        if (jar.toString().startsWith("\\\\"))
            throw new IOException("The Domleaf JAR resolves to a network path. Pass an explicit DLL path.");
        String local = System.getenv("LOCALAPPDATA");
        if (local == null || local.isBlank())
            throw new IOException("LOCALAPPDATA is unavailable. Pass an explicit DLL path.");
        Path cache = Path.of(local);
        if (!cache.startsWith(Path.of(System.getProperty("user.home")).toRealPath()))
            throw new IOException("Expected LOCALAPPDATA in the user profile. Pass an explicit DLL path.");
        return extract(jar, cache);
    }

    // One writer per JVM. The file lock also serializes independent applications.
    static synchronized Path extract(Path source, Path local) throws IOException {
        try (var jar = new JarFile(source.toFile())) {
            var entries = jar.stream().filter(e -> ENTRY.equals(e.getName())).limit(2).toList();
            if (entries.isEmpty())
                throw new FileNotFoundException("No " + ENTRY + " in " + source + ". Pass an explicit DLL path.");
            if (entries.size() != 1) throw new IOException("Duplicate " + ENTRY + " in " + source);
            var entry = entries.getFirst();
            String digest = sha256(jar.getInputStream(entry));
            Path directory = cache(local, digest);
            Path lock = directory.resolve("extract.lock");
            try (var channel = FileChannel.open(lock, CREATE, WRITE, NOFOLLOW_LINKS);
                    var ignored = channel.lock()) {
                Path target = directory.resolve("Domleaf.dll");
                if (Files.notExists(target, NOFOLLOW_LINKS)) {
                    publish(jar, entry, digest, target);
                } else {
                    checkPrivate(target, Files.getOwner(directory), false);
                    verify(target, digest);
                }
                return target;
            }
        }
    }

    private static Path cache(Path local, String digest) throws IOException {
        if (!local.isAbsolute() || local.toString().startsWith("\\\\") || !local.toRealPath().equals(local))
            throw new IOException("Expected a local user profile cache: " + local);
        var user = local.getFileSystem().getUserPrincipalLookupService()
                .lookupPrincipalByName(System.getProperty("user.name"));
        if (!Files.getOwner(local).equals(user))
            throw new IOException("Unexpected cache owner: " + local);
        var access = AclEntry.newBuilder().setType(AclEntryType.ALLOW).setPrincipal(user)
                .setPermissions(EnumSet.allOf(AclEntryPermission.class))
                .setFlags(AclEntryFlag.DIRECTORY_INHERIT, AclEntryFlag.FILE_INHERIT).build();
        var acl = new FileAttribute<List<AclEntry>>() {
            public String name() { return "acl:acl"; }
            public List<AclEntry> value() { return List.of(access); }
        };
        Path dir = local;
        for (String part : List.of("Domleaf", "native", "win-x64", digest)) {
            dir = dir.resolve(part);
            try {
                Files.createDirectory(dir, acl);
            } catch (FileAlreadyExistsException exists) {
                // A concurrent installer may have created this directory.
            }
            checkPrivate(dir, user, true);
        }
        return dir;
    }

    private static void checkPrivate(Path path, UserPrincipal user, boolean directory) throws IOException {
        var attrs = Files.readAttributes(path, BasicFileAttributes.class, NOFOLLOW_LINKS);
        var acl = Files.getFileAttributeView(path, AclFileAttributeView.class, NOFOLLOW_LINKS);
        if (!(directory ? attrs.isDirectory() : attrs.isRegularFile())
                || attrs.isOther() || !path.toRealPath().equals(path)
                || acl == null || !acl.getOwner().equals(user))
            throw new IOException("Unexpected Domleaf cache path or owner: " + path);
        var entries = acl.getAcl();
        if (entries.isEmpty() || entries.stream().anyMatch(e ->
                e.type() == AclEntryType.ALLOW && !user.equals(e.principal())))
            throw new IOException("Expected a private Domleaf cache: " + path);
    }

    private static void publish(JarFile jar, ZipEntry entry, String digest, Path target) throws IOException {
        Path temp = Files.createTempFile(target.getParent(), "Domleaf-", ".tmp");
        try {
            try (var in = jar.getInputStream(entry); var out = Files.newOutputStream(temp, WRITE, NOFOLLOW_LINKS)) {
                in.transferTo(out);
            }
            checkPrivate(temp, Files.getOwner(target.getParent()), false);
            verify(temp, digest);
            Files.move(temp, target, StandardCopyOption.ATOMIC_MOVE);
        } finally {
            Files.deleteIfExists(temp);
        }
    }

    private static String sha256(InputStream source) throws IOException {
        try (source) {
            var hash = MessageDigest.getInstance("SHA-256");
            new DigestInputStream(source, hash).transferTo(OutputStream.nullOutputStream());
            return HexFormat.of().formatHex(hash.digest());
        } catch (NoSuchAlgorithmException error) {
            throw new IOException("SHA-256 unavailable.", error);
        }
    }

    private static void verify(Path file, String expected) throws IOException {
        if (!expected.equals(sha256(Files.newInputStream(file, NOFOLLOW_LINKS))))
            throw new IOException("Domleaf runtime hash mismatch: " + file);
        try (var image = new RandomAccessFile(file.toFile(), "r")) {
            if (image.length() < 64 || image.readUnsignedShort() != 0x4d5a)
                throw new IOException("Invalid DOS header: " + file);
            image.seek(60);
            long offset = Integer.toUnsignedLong(Integer.reverseBytes(image.readInt()));
            if (offset < 64 || offset > image.length() - 6)
                throw new IOException("Invalid PE offset: " + file);
            image.seek(offset);
            if (image.readInt() != 0x50450000) throw new IOException("Invalid PE signature: " + file);
            if (Short.reverseBytes(image.readShort()) != (short) 0x8664)
                throw new IOException("Expected an AMD64 runtime: " + file);
        }
    }
}