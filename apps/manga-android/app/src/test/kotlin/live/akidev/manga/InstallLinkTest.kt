package live.akidev.manga

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class InstallLinkTest {
    @Test
    fun readsTheAddLinkFromTheInstallTag() {
        val tag = "utm_source=akidev_web&utm_medium=add_link&add=https%3A%2F%2Fapp.akidev.live%2Fadd%3Furl%3Dhttps%253A%252F%252Fexample.org%252Fa.json"
        assertEquals("https://app.akidev.live/add?url=https%3A%2F%2Fexample.org%2Fa.json", InstallLink.addressIn(tag))
    }

    @Test
    fun ignoresTagsWithNoAddLinkOrAnotherSite() {
        assertNull(InstallLink.addressIn("utm_source=google-play&utm_medium=organic"))
        assertNull(InstallLink.addressIn("add=https%3A%2F%2Fevil.test%2Fadd%3Furl%3Dx"))
        assertNull(InstallLink.addressIn("add=akimanga%3A%2F%2Fadd-repo%3Furl%3Dx"))
    }
}
