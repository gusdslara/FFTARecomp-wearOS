package com.fftarecomp.port.wear;

import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.Locale;

/**
 * Game specific rules for the ROM transfer (Wi-Fi, watch network or Bluetooth): the player's own
 * Final Fantasy Tactics Advance .gba, installed as wifi-upload.gba in the drop folder and copied
 * by {@link WearActivity}. The exact SHA-1/SHA-256 check happens later in NativeBridge.load.
 */
final class RomInboxConfig {
    private RomInboxConfig() {}

    static final String GAME = "Final Fantasy Tactics Advance";
    static final int ACCENT = 0xFFEDC261;
    static final String ACCEPT = ".gba,.agb,.bin,application/octet-stream";
    /** Largest GBA cartridge is 32 MB. */
    static final long MAX_UPLOAD = 32L << 20;
    static final boolean MULTI = false;

    static String hint(String lang) {
        return "pt".equals(lang)
                ? "Envie a ROM .gba sem modificações do seu cartucho de Final Fantasy Tactics Advance (EUA ou Europa). Arquivos .zip não funcionam: descompacte antes."
                : "Send the unmodified .gba ROM dumped from your Final Fantasy Tactics Advance cartridge (USA or Europe). .zip files do not work: extract it first.";
    }

    private static boolean archive(String n) {
        return n.endsWith(".zip") || n.endsWith(".7z") || n.endsWith(".rar");
    }

    static boolean wants(String name, long size) {
        String n = name == null ? "" : name.toLowerCase(Locale.ROOT);
        return size >= 0xC0 && size <= MAX_UPLOAD && !archive(n);
    }

    static String refuseKey(String name, long size) { return "notRom"; }

    static long extraSpace(String name, long size) { return 0; }

    static File install(List<File> staged, File targetDir, RomInbox.Progress p) throws RomInbox.Refused {
        if (staged.isEmpty()) throw new RomInbox.Refused("notRom");
        File f = staged.get(0);
        String code = gameCode(f);
        if (code == null) throw new RomInbox.Refused("notRom");
        // Only the USA (AFXE) and Europe (AFXP) releases are supported by the recompiled core.
        if (!"AFXE".equals(code) && !"AFXP".equals(code)) throw new RomInbox.Refused("wrongGame");
        File dest = new File(targetDir, "wifi-upload.gba");
        dest.delete();
        if (!f.renameTo(dest)) throw new RomInbox.Refused("cut");
        return dest;
    }

    /** Game code at 0xAC of a GBA header, or null if the file is not a GBA ROM. */
    static String gameCode(File f) {
        byte[] header = new byte[0xC0];
        try (InputStream in = new FileInputStream(f)) {
            int off = 0;
            while (off < header.length) {
                int n = in.read(header, off, header.length - off);
                if (n < 0) return null;
                off += n;
            }
        } catch (IOException e) {
            return null;
        }
        if ((header[0xB2] & 0xFF) != 0x96) return null;  // fixed value in every GBA header
        return new String(header, 0xAC, 4, StandardCharsets.US_ASCII);
    }
}
