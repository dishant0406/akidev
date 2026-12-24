package live.akidev.manga

import live.akidev.manga.design.PictureFiles
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import kotlin.random.Random

/** The pictures kept on disk: whatever happens to the folder meanwhile, keeping one never throws (it used to end the app). */
class PictureFilesTest {
    @get:Rule val temporary = TemporaryFolder()

    private val folder by lazy { File(temporary.root, "images") }

    private fun names() = folder.list().orEmpty().toList()

    @Test
    fun aKeptPictureIsReadBackAndLeavesNothingElseBehind() {
        val files = PictureFiles(folder, 1000)
        val file = files.file("https://example.org/1.jpg")
        files.keep(file, byteArrayOf(1, 2, 3))
        assertArrayEquals(byteArrayOf(1, 2, 3), files.read(file))
        assertEquals(listOf(file.name), names())
    }

    @Test
    fun aFolderAndroidEmptiedIsMadeAgain() {
        val files = PictureFiles(folder, 1000)
        folder.deleteRecursively()
        val file = files.file("https://example.org/1.jpg")
        files.keep(file, byteArrayOf(1))
        assertTrue(file.exists())
    }

    @Test
    fun aPictureThatCannotBeWrittenIsNotKept() {
        // A file stands where the folder should be, so nothing can be written there.
        folder.writeText("not a folder")
        val files = PictureFiles(folder, 1000)
        val file = files.file("https://example.org/1.jpg")
        files.keep(file, byteArrayOf(1))
        assertFalse(file.exists())
        assertNull(files.read(file))
    }

    @Test
    fun theOnesLookedAtLongestAgoGoFirst() {
        val files = PictureFiles(folder, 100)
        val old = List(10) { files.file("https://example.org/$it.jpg").apply { writeBytes(ByteArray(10)); setLastModified(1_000_000L + it * 10_000) } }
        files.keep(files.file("https://example.org/new.jpg"), ByteArray(10))
        // 110 bytes are over the limit of 100, so the oldest go until 75 or less are left.
        assertEquals(List(10) { it >= 4 }, old.map { it.exists() })
        assertTrue(files.file("https://example.org/new.jpg").exists())
    }

    @Test
    fun picturesLookedAtWhileTheOldestAreSortedOutDoNoHarm() {
        // Every look at a picture changes its time, also in the middle of the sort.
        class Restless(path: String, private val times: Random) : File(path) {
            override fun lastModified() = times.nextLong(1, 1_000_000)
            override fun length() = 10L
        }
        folder.mkdirs()
        // The sort notices the change only in some orders, so many are tried. The numbers are the same on every run.
        repeat(200) { seed ->
            val times = Random(seed)
            val busy = object : File(folder.path) {
                override fun listFiles(): Array<File> = Array(1000) { Restless("$path/$it", times) }
            }
            val files = PictureFiles(busy, 100)
            files.keep(files.file("https://example.org/1.jpg"), byteArrayOf(1))
        }
    }
}
