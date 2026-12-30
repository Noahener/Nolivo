package com.nolivo.app

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.io.File
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Reference Android Keystore wrapper for Nolivo's optional "Keep unlocked on
 * this device" convenience.
 *
 * Security model:
 * - Archive data itself is ALWAYS encrypted by SQLCipher in Rust (nolivo-core).
 * - This helper wraps exported data keys with a non-exportable AES-256-GCM key
 *   inside Android Keystore (never plaintext, never synced via Auto Backup).
 * - Wrapped blobs live under `noBackupFilesDir/nolivo-keystore/`.
 * - One blob per profile folder hash, preserving strict profile isolation.
 * - Status: REFERENCE MODULE — requires a Tauri Android plugin bridge and
 *   device/emulator testing before enabling in production builds.
 */
object NolivoKeystore {
    private const val KEYSTORE_PROVIDER = "AndroidKeyStore"
    private const val KEY_ALIAS = "com.nolivo.app.keywrap.v1"
    private const val TRANSFORMATION = "AES/GCM/NoPadding"
    private const val GCM_TAG_BITS = 128
    private const val IV_BYTES = 12

    private fun getOrCreateKey(): SecretKey {
        val store = KeyStore.getInstance(KEYSTORE_PROVIDER).apply { load(null) }
        (store.getKey(KEY_ALIAS, null) as? SecretKey)?.let { return it }

        val spec = KeyGenParameterSpec.Builder(
            KEY_ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .setRandomizedEncryptionRequired(true)
            .build()

        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE_PROVIDER)
            .apply { init(spec) }
            .generateKey()
    }

    private fun blobFile(context: Context, profileKey: String): File {
        val dir = File(context.noBackupFilesDir, "nolivo-keystore").apply { mkdirs() }
        val safeName = Base64.encodeToString(
            profileKey.toByteArray(Charsets.UTF_8),
            Base64.URL_SAFE or Base64.NO_WRAP or Base64.NO_PADDING,
        )
        return File(dir, "$safeName.gcm")
    }

    fun store(context: Context, profileKey: String, exportedKeys: String) {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, getOrCreateKey())
        val iv = cipher.iv
        require(iv.size == IV_BYTES) { "unexpected GCM IV length" }
        val ciphertext = cipher.doFinal(exportedKeys.toByteArray(Charsets.UTF_8))
        val target = blobFile(context, profileKey)
        val tmp = File(target.parentFile, "${target.name}.tmp")
        tmp.writeBytes(iv + ciphertext)
        if (!tmp.renameTo(target)) {
            target.writeBytes(iv + ciphertext)
            tmp.delete()
        }
    }

    fun load(context: Context, profileKey: String): String? {
        val file = blobFile(context, profileKey)
        if (!file.exists()) return null
        val bytes = file.readBytes()
        if (bytes.size <= IV_BYTES) return null
        val iv = bytes.copyOfRange(0, IV_BYTES)
        val ciphertext = bytes.copyOfRange(IV_BYTES, bytes.size)
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.DECRYPT_MODE, getOrCreateKey(), GCMParameterSpec(GCM_TAG_BITS, iv))
        return String(cipher.doFinal(ciphertext), Charsets.UTF_8)
    }

    fun forget(context: Context, profileKey: String) {
        blobFile(context, profileKey).delete()
    }
}
