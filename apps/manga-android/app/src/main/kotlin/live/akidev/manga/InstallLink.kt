package live.akidev.manga

import android.content.Context
import androidx.core.content.edit
import com.android.installreferrer.api.InstallReferrerClient
import com.android.installreferrer.api.InstallReferrerStateListener
import java.net.URLDecoder

/**
 * The add link that sent the person to Google Play. The web page (apps/web, `androidLink`) puts it in the install tag, so after
 * the first start the app can open the same add sheet the link meant. It is read once per install.
 */
object InstallLink {
    private const val ADD_PAGE = "https://app.akidev.live/add"

    /** The add link inside an install tag, or null. Only our own add pages count: anyone can write a tag. */
    fun addressIn(referrer: String): String? {
        val value = referrer.split("&").firstOrNull { it.startsWith("add=") }?.removePrefix("add=") ?: return null
        val link = URLDecoder.decode(value, "UTF-8")
        return link.takeIf { it.startsWith("$ADD_PAGE?") || it.startsWith("$ADD_PAGE-source?") }
    }

    /** Calls [onLink] with the add link, if this install came from one. Does nothing after the first call. */
    fun read(context: Context, onLink: (String) -> Unit) {
        val store = context.getSharedPreferences("aki", Context.MODE_PRIVATE)
        if (store.getBoolean("installReferrerRead", false)) return
        val client = InstallReferrerClient.newBuilder(context).build()
        client.startConnection(object : InstallReferrerStateListener {
            override fun onInstallReferrerSetupFinished(code: Int) {
                if (code == InstallReferrerClient.InstallReferrerResponse.OK) {
                    store.edit { putBoolean("installReferrerRead", true) }
                    addressIn(client.installReferrer.installReferrer)?.let(onLink)
                }
                // Any other answer (Play missing, busy) is tried again on the next start.
                client.endConnection()
            }

            override fun onInstallReferrerServiceDisconnected() {}
        })
    }
}
