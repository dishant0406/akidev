package live.akidev.manga.design

import java.io.File
import java.io.IOException
import java.security.MessageDigest

/**
 * The pictures kept on disk, one file per address. Several pictures are written, read and removed at the same time, and Android may
 * empty the cache folder while the app runs. So nothing here fails: a picture that cannot be kept is fetched again next time.
 */
class PictureFiles(private val folder: File, private val limit: Long) {
    init {
        folder.mkdirs()
    }

    /** Where the picture of an address is kept, whether or not it is there yet. */
    fun file(url: String) = File(folder, hash(url))

    /** What was kept, marked as looked at just now. Null when it is no longer there. */
    fun read(file: File): ByteArray? {
        file.setLastModified(System.currentTimeMillis())
        return try {
            file.readBytes()
        } catch (_: IOException) {
            null
        }
    }

    /**
     * Keeps a picture. It is written under a name of its own first, so a half-written file is never taken for a whole one and the same
     * picture arriving at two widths never shares a file.
     */
    fun keep(file: File, bytes: ByteArray) {
        var partial: File? = null
        try {
            folder.mkdirs()
            partial = File.createTempFile(file.name, ".part", folder)
            partial.writeBytes(bytes)
            partial.renameTo(file)
        } catch (_: IOException) {
            // The folder went away or the phone is full: the picture is on screen, it is only not kept.
        } finally {
            partial?.delete()
        }
        trim()
    }

    fun clear() {
        folder.listFiles()?.forEach { it.delete() }
    }

    /**
     * When the pictures kept pass the limit, the ones looked at longest ago go. Each time is read once, before sorting: reading a
     * picture changes its time, and a sort whose keys change under it throws.
     */
    @Synchronized
    private fun trim() {
        val kept = folder.listFiles()?.map { Kept(it, it.lastModified(), it.length()) } ?: return
        var total = kept.sumOf { it.size }
        if (total <= limit) return
        for (picture in kept.sortedBy { it.seen }) {
            total -= picture.size
            picture.file.delete()
            if (total <= limit * 3 / 4) break
        }
    }

    private class Kept(val file: File, val seen: Long, val size: Long)

    private fun hash(text: String) = MessageDigest.getInstance("SHA-1").digest(text.toByteArray()).joinToString("") { "%02x".format(it) }
}
