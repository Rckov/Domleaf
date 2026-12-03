package org.domleaf;

import static org.junit.jupiter.api.Assertions.*;

import java.lang.foreign.MemoryLayout;
import java.lang.foreign.StructLayout;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashSet;
import java.util.Locale;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.condition.EnabledIfEnvironmentVariable;

class SdkTest {
    @Test
    void x64LayoutsMatchTheAbi() throws Exception {
        var names = new HashSet<String>();
        for (var line : Files.readAllLines(Path.of("native/tests/windows/layout-x64.txt"))) {
            var parts = line.split(" ");
            var name = parts[0];
            assertTrue(names.add(name), name);
            var layout = (StructLayout) Abi.class.getDeclaredField(name.toUpperCase(Locale.ROOT)).get(null);
            assertEquals(Long.parseLong(parts[1]), layout.byteSize(), name);
            assertEquals(Long.parseLong(parts[2]), layout.byteAlignment(), name);
            assertEquals(parts.length - 3, layout.memberLayouts().stream().filter(m -> m.name().isPresent()).count(), name);
            for (int i = 3; i < parts.length; i++) {
                var field = parts[i].split("=");
                var offset = layout.byteOffset(MemoryLayout.PathElement.groupElement(field[0]));
                assertEquals(Long.parseLong(field[1]), offset, name + "." + field[0]);
            }
        }
        assertEquals(20, names.size());
    }

    @Test
    @EnabledIfEnvironmentVariable(named = "DOMLEAF_TEST_ABI7_DLL", matches = ".+")
    void rejectsIncompatibleLibrary() {
        var path = Path.of(System.getenv("DOMLEAF_TEST_ABI7_DLL"));
        var failure = assertThrows(DomleafException.class, () -> new Abi(path));
        assertEquals(ErrorCode.ABI_MISMATCH, failure.code());
    }

    @Test
    void capabilitiesAgreeWithCurrentPreferences() {
        var dll = Path.of(System.getenv().getOrDefault("DOMLEAF_TEST_DLL", "target/release/Domleaf.dll"));
        try (var app = new Application(dll, uri -> null)) {
            var result = app.capabilities().stage().toCompletableFuture();
            var theme = app.preferences().theme();
            assertFalse(result.isDone());
            app.run();
            var available = result.getNow(null).available();
            assertTrue(available.contains(Desktop.Capability.MESSAGE_DIALOG));
            assertEquals(theme != Desktop.Theme.UNSPECIFIED, available.contains(Desktop.Capability.THEME));
        }
    }
}