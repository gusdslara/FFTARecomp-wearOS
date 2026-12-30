package com.fftarecomp.port

import android.content.Context
import java.io.File
import java.io.FileNotFoundException

/** Personal builds only (build-with-rom.sh): the owner's ROM travels inside the APK. */
object PersonalBuild {
    /** Puts the bundled ROM at [rom] on the first start. Public builds have none and do nothing. */
    fun importRom(context: Context, rom: File) {
        if (rom.isFile) return
        val part = File(rom.path + ".part")
        try {
            context.assets.open("rom.gba").use { source -> part.outputStream().use { source.copyTo(it) } }
            part.renameTo(rom)
        } catch (_: FileNotFoundException) {
        } finally { part.delete() }
    }
}
