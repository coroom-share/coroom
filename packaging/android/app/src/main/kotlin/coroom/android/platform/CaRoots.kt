package coroom.android.platform

import java.security.KeyStore
import java.security.cert.X509Certificate
import java.util.Base64

object CaRoots {
    private const val STORE = "AndroidCAStore"

    fun pem(): String {
        val store = KeyStore.getInstance(STORE).apply { load(null) }
        val encoder = Base64.getMimeEncoder(64, "\n".toByteArray(Charsets.US_ASCII))
        return buildString {
            for (alias in store.aliases()) {
                val certificate = store.getCertificate(alias) as? X509Certificate ?: continue
                append("-----BEGIN CERTIFICATE-----\n")
                append(encoder.encodeToString(certificate.encoded))
                append("\n-----END CERTIFICATE-----\n")
            }
        }
    }
}
