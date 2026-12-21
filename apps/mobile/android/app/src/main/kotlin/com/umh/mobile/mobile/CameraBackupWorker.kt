package com.umh.mobile.mobile

import android.content.ContentUris
import android.content.Context
import android.net.Uri
import android.os.Build
import android.provider.MediaStore
import androidx.work.Worker
import androidx.work.WorkerParameters
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.net.HttpURLConnection
import java.net.URL

/**
 * Android WorkManager background worker for incremental camera-roll backup.
 *
 * Queries Android [MediaStore] for newly added images/videos since the last watermark,
 * uploads each item through UMH's chunked upload API (`/api/v1/files/upload/{init,chunk,commit}`)
 * using the configured Bearer token, and respects WorkManager cancellation (`isStopped`)
 * and OS battery/network constraints.
 */
class CameraBackupWorker(
    appContext: Context,
    workerParams: WorkerParameters
) : Worker(appContext, workerParams) {

    data class ScannedMediaAsset(
        val id: String,
        val name: String,
        val contentUri: String,
        val mimeType: String,
        val sizeBytes: Long,
        val modifiedEpochMs: Long,
        val relativePath: String
    )

    override fun doWork(): Result {
        val prefs = applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val targetRootId = inputData.getString(KEY_TARGET_ROOT_ID)
            ?: prefs.getString(KEY_TARGET_ROOT_ID, "camera-roll")
            ?: "camera-roll"
        val hubUrl = prefs.getString(KEY_HUB_URL, null)?.trim()?.trimEnd('/')
        val authToken = prefs.getString(KEY_AUTH_TOKEN, null)?.trim()

        prefs.edit()
            .putLong(KEY_LAST_EXECUTED_MS, System.currentTimeMillis())
            .putString(KEY_TARGET_ROOT_ID, targetRootId)
            .apply()

        if (hubUrl.isNullOrBlank()) {
            return Result.success()
        }

        // 1. Verify Hub reachability before reading MediaStore bytes.
        if (!pingHub(hubUrl)) {
            return Result.retry()
        }

        // If user has not configured an auth token yet, stop cleanly without retrying forever.
        if (authToken.isNullOrBlank()) {
            return Result.success()
        }

        val lastWatermarkMs = prefs.getLong(KEY_LAST_MEDIA_MODIFIED_MS, 0L)
        val uploadedSet = prefs.getStringSet(KEY_UPLOADED_URIS, emptySet())?.toMutableSet()
            ?: mutableSetOf()

        val assets = scanMediaStore(
            context = applicationContext,
            sinceEpochMs = lastWatermarkMs,
            limit = MAX_BACKGROUND_BATCH
        )

        var maxModifiedMs = lastWatermarkMs
        var uploadedNow = 0

        for (asset in assets) {
            if (isStopped) {
                break
            }
            if (uploadedSet.contains(asset.contentUri)) {
                if (asset.modifiedEpochMs > maxModifiedMs) {
                    maxModifiedMs = asset.modifiedEpochMs
                }
                continue
            }
            if (asset.sizeBytes <= 0L || asset.sizeBytes > MAX_SINGLE_ASSET_BYTES) {
                continue
            }

            val bytes = readContentUriBytes(applicationContext, asset.contentUri, MAX_SINGLE_ASSET_BYTES)
                ?: continue

            val ok = uploadAssetChunked(
                hubUrl = hubUrl,
                authToken = authToken,
                targetRootId = targetRootId,
                asset = asset,
                bytes = bytes
            )
            if (!ok) {
                // Save partial progress and let WorkManager back off & retry.
                persistProgress(prefs, uploadedSet, maxModifiedMs, uploadedNow)
                return Result.retry()
            }

            uploadedSet.add(asset.contentUri)
            uploadedNow++
            if (asset.modifiedEpochMs > maxModifiedMs) {
                maxModifiedMs = asset.modifiedEpochMs
            }
        }

        persistProgress(prefs, uploadedSet, maxModifiedMs, uploadedNow)
        return Result.success()
    }

    private fun persistProgress(
        prefs: android.content.SharedPreferences,
        uploadedSet: Set<String>,
        maxModifiedMs: Long,
        uploadedNow: Int
    ) {
        val trimmedSet = if (uploadedSet.size > 5000) {
            uploadedSet.toList().takeLast(5000).toSet()
        } else {
            uploadedSet
        }
        prefs.edit()
            .putStringSet(KEY_UPLOADED_URIS, trimmedSet)
            .putLong(KEY_LAST_MEDIA_MODIFIED_MS, maxModifiedMs)
            .putInt(KEY_LAST_UPLOADED_COUNT, uploadedNow)
            .apply()
    }

    private fun pingHub(hubUrl: String): Boolean {
        return try {
            val url = URL("$hubUrl/api/v1/system/ping")
            val conn = (url.openConnection() as HttpURLConnection).apply {
                requestMethod = "GET"
                connectTimeout = 5000
                readTimeout = 5000
            }
            val code = conn.responseCode
            conn.disconnect()
            code in 200..299
        } catch (_: Exception) {
            false
        }
    }

    private fun uploadAssetChunked(
        hubUrl: String,
        authToken: String,
        targetRootId: String,
        asset: ScannedMediaAsset,
        bytes: ByteArray
    ): Boolean {
        return try {
            // 1. Init upload session
            val initPayload = JSONObject().apply {
                put("root_id", targetRootId)
                put("path", "/MobileBackup/${asset.name}")
                put("total_size_bytes", bytes.size)
            }.toString()

            val initResp = postJson("$hubUrl/api/v1/files/upload/init", authToken, initPayload)
                ?: return false
            val uploadId = initResp.optString("upload_id", "")
            if (uploadId.isBlank()) return false
            val chunkSize = initResp.optInt("chunk_size_bytes", 262144).coerceAtLeast(16384)

            // 2. Upload chunks sequentially
            var offset = 0
            var chunkIndex = 0
            while (offset < bytes.size) {
                if (isStopped) return false
                val end = minOf(offset + chunkSize, bytes.size)
                val slice = bytes.copyOfRange(offset, end)
                val chunkUrl = "$hubUrl/api/v1/files/upload/$uploadId/chunk/$chunkIndex"
                if (!putChunk(chunkUrl, authToken, offset, slice)) {
                    return false
                }
                offset = end
                chunkIndex++
            }

            // 3. Commit upload session
            val commitResp = postJson("$hubUrl/api/v1/files/upload/$uploadId/commit", authToken, "{}")
            commitResp != null
        } catch (_: Exception) {
            false
        }
    }

    private fun postJson(urlStr: String, authToken: String, body: String): JSONObject? {
        val conn = (URL(urlStr).openConnection() as HttpURLConnection).apply {
            requestMethod = "POST"
            doOutput = true
            connectTimeout = 10000
            readTimeout = 15000
            setRequestProperty("Authorization", "Bearer $authToken")
            setRequestProperty("Content-Type", "application/json")
        }
        return try {
            conn.outputStream.use { it.write(body.toByteArray(Charsets.UTF_8)) }
            val code = conn.responseCode
            if (code !in 200..299) return null
            val text = conn.inputStream.bufferedReader().use { it.readText() }
            if (text.isBlank()) JSONObject() else JSONObject(text)
        } finally {
            conn.disconnect()
        }
    }

    private fun putChunk(urlStr: String, authToken: String, offset: Int, bytes: ByteArray): Boolean {
        val conn = (URL(urlStr).openConnection() as HttpURLConnection).apply {
            requestMethod = "PUT"
            doOutput = true
            connectTimeout = 10000
            readTimeout = 30000
            setRequestProperty("Authorization", "Bearer $authToken")
            setRequestProperty("Content-Type", "application/octet-stream")
            setRequestProperty("X-Upload-Offset", offset.toString())
        }
        return try {
            conn.outputStream.use { it.write(bytes) }
            conn.responseCode in 200..299
        } finally {
            conn.disconnect()
        }
    }

    companion object {
        const val PREFS_NAME = "umh_camera_backup"
        const val UNIQUE_PERIODIC_WORK = "umh_camera_auto_backup"
        const val UNIQUE_IMMEDIATE_WORK = "umh_camera_auto_backup_now"
        const val KEY_TARGET_ROOT_ID = "targetRootId"
        const val KEY_WIFI_ONLY = "wifiOnly"
        const val KEY_HUB_URL = "hubUrl"
        const val KEY_AUTH_TOKEN = "authToken"
        const val KEY_LAST_EXECUTED_MS = "lastExecutedMs"
        const val KEY_LAST_MEDIA_MODIFIED_MS = "lastMediaModifiedMs"
        const val KEY_UPLOADED_URIS = "uploadedUris"
        const val KEY_LAST_UPLOADED_COUNT = "lastUploadedCount"
        const val KEY_PERSISTED_SAF_URIS = "persistedSafUris"
        const val MAX_BACKGROUND_BATCH = 25
        const val MAX_SINGLE_ASSET_BYTES = 128L * 1024L * 1024L

        fun scanMediaStore(
            context: Context,
            sinceEpochMs: Long = 0L,
            limit: Int = 100
        ): List<ScannedMediaAsset> {
            val results = mutableListOf<ScannedMediaAsset>()
            val sinceSecs = (sinceEpochMs / 1000L).coerceAtLeast(0L)
            val collections = listOf(
                MediaStore.Images.Media.EXTERNAL_CONTENT_URI to "image/jpeg",
                MediaStore.Video.Media.EXTERNAL_CONTENT_URI to "video/mp4"
            )

            for ((collection, defaultMime) in collections) {
                if (results.size >= limit) break
                val projection = mutableListOf(
                    MediaStore.MediaColumns._ID,
                    MediaStore.MediaColumns.DISPLAY_NAME,
                    MediaStore.MediaColumns.MIME_TYPE,
                    MediaStore.MediaColumns.SIZE,
                    MediaStore.MediaColumns.DATE_MODIFIED
                )
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    projection.add(MediaStore.MediaColumns.RELATIVE_PATH)
                }

                val selection = if (sinceSecs > 0L) {
                    "${MediaStore.MediaColumns.DATE_MODIFIED} >= ?"
                } else {
                    null
                }
                val selectionArgs = if (sinceSecs > 0L) arrayOf(sinceSecs.toString()) else null
                val sortOrder = "${MediaStore.MediaColumns.DATE_MODIFIED} ASC"

                try {
                    context.contentResolver.query(
                        collection,
                        projection.toTypedArray(),
                        selection,
                        selectionArgs,
                        sortOrder
                    )?.use { cursor ->
                        val idIdx = cursor.getColumnIndexOrThrow(MediaStore.MediaColumns._ID)
                        val nameIdx = cursor.getColumnIndexOrThrow(MediaStore.MediaColumns.DISPLAY_NAME)
                        val mimeIdx = cursor.getColumnIndex(MediaStore.MediaColumns.MIME_TYPE)
                        val sizeIdx = cursor.getColumnIndex(MediaStore.MediaColumns.SIZE)
                        val modIdx = cursor.getColumnIndex(MediaStore.MediaColumns.DATE_MODIFIED)
                        val relIdx = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                            cursor.getColumnIndex(MediaStore.MediaColumns.RELATIVE_PATH)
                        } else {
                            -1
                        }

                        while (cursor.moveToNext() && results.size < limit) {
                            val id = cursor.getLong(idIdx)
                            val name = cursor.getString(nameIdx) ?: "IMG_$id"
                            val mime = if (mimeIdx >= 0) cursor.getString(mimeIdx) ?: defaultMime else defaultMime
                            val size = if (sizeIdx >= 0) cursor.getLong(sizeIdx) else 0L
                            val modSecs = if (modIdx >= 0) cursor.getLong(modIdx) else 0L
                            val relPath = if (relIdx >= 0) cursor.getString(relIdx) ?: "" else ""
                            val uri = ContentUris.withAppendedId(collection, id).toString()

                            results.add(
                                ScannedMediaAsset(
                                    id = id.toString(),
                                    name = name,
                                    contentUri = uri,
                                    mimeType = mime,
                                    sizeBytes = size,
                                    modifiedEpochMs = modSecs * 1000L,
                                    relativePath = relPath
                                )
                            )
                        }
                    }
                } catch (_: SecurityException) {
                    // Photo/video media permission not yet granted by user.
                }
            }

            return results.sortedBy { it.modifiedEpochMs }.take(limit)
        }

        fun readContentUriBytes(
            context: Context,
            contentUri: String,
            maxBytes: Long = MAX_SINGLE_ASSET_BYTES
        ): ByteArray? {
            return try {
                val uri = Uri.parse(contentUri)
                context.contentResolver.openInputStream(uri)?.use { input ->
                    val out = ByteArrayOutputStream()
                    val buf = ByteArray(16384)
                    var total = 0L
                    while (true) {
                        val read = input.read(buf)
                        if (read <= 0) break
                        total += read
                        if (total > maxBytes) {
                            return null
                        }
                        out.write(buf, 0, read)
                    }
                    out.toByteArray()
                }
            } catch (_: Exception) {
                null
            }
        }
    }
}
