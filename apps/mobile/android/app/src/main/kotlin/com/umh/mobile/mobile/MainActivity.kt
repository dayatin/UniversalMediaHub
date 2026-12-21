package com.umh.mobile.mobile

import android.app.Activity
import android.content.Context
import android.content.Intent
import androidx.work.Constraints
import androidx.work.Data
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel
import java.util.concurrent.TimeUnit

class MainActivity : FlutterActivity() {
    companion object {
        private const val BACKUP_CHANNEL = "com.umh.mobile/background_backup"
        private const val REQUEST_CODE_SAF_TREE = 4102
        private const val REQUEST_CODE_OPEN_DOCUMENT = 4103
    }

    private var pendingSafResult: MethodChannel.Result? = null
    private var pendingDocResult: MethodChannel.Result? = null
    private var pendingDocMaxBytes: Long = CameraBackupWorker.MAX_SINGLE_ASSET_BYTES

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)

        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, BACKUP_CHANNEL)
            .setMethodCallHandler { call, result ->
                val workManager = WorkManager.getInstance(applicationContext)
                val prefs = applicationContext.getSharedPreferences(
                    CameraBackupWorker.PREFS_NAME,
                    Context.MODE_PRIVATE
                )

                when (call.method) {
                    "schedulePeriodicBackup" -> {
                        val wifiOnly = call.argument<Boolean>("wifiOnly") ?: true
                        val targetRootId = call.argument<String>("targetRootId") ?: "camera-roll"
                        val intervalMinutes = (call.argument<Int>("intervalMinutes") ?: 360)
                            .toLong()
                            .coerceAtLeast(15L)

                        prefs.edit()
                            .putBoolean(CameraBackupWorker.KEY_WIFI_ONLY, wifiOnly)
                            .putString(CameraBackupWorker.KEY_TARGET_ROOT_ID, targetRootId)
                            .apply()

                        val constraints = Constraints.Builder()
                            .setRequiredNetworkType(
                                if (wifiOnly) NetworkType.UNMETERED else NetworkType.CONNECTED
                            )
                            .setRequiresBatteryNotLow(true)
                            .build()

                        val inputData = Data.Builder()
                            .putString(CameraBackupWorker.KEY_TARGET_ROOT_ID, targetRootId)
                            .build()

                        val request = PeriodicWorkRequestBuilder<CameraBackupWorker>(
                            intervalMinutes,
                            TimeUnit.MINUTES
                        )
                            .setConstraints(constraints)
                            .setInputData(inputData)
                            .build()

                        workManager.enqueueUniquePeriodicWork(
                            CameraBackupWorker.UNIQUE_PERIODIC_WORK,
                            ExistingPeriodicWorkPolicy.UPDATE,
                            request
                        )
                        result.success(true)
                    }

                    "scheduleImmediateBackup" -> {
                        val wifiOnly = call.argument<Boolean>("wifiOnly") ?: true
                        val targetRootId = call.argument<String>("targetRootId") ?: "camera-roll"
                        val constraints = Constraints.Builder()
                            .setRequiredNetworkType(
                                if (wifiOnly) NetworkType.UNMETERED else NetworkType.CONNECTED
                            )
                            .build()
                        val inputData = Data.Builder()
                            .putString(CameraBackupWorker.KEY_TARGET_ROOT_ID, targetRootId)
                            .build()

                        val request = OneTimeWorkRequestBuilder<CameraBackupWorker>()
                            .setConstraints(constraints)
                            .setInputData(inputData)
                            .build()

                        workManager.enqueueUniqueWork(
                            CameraBackupWorker.UNIQUE_IMMEDIATE_WORK,
                            ExistingWorkPolicy.REPLACE,
                            request
                        )
                        result.success(true)
                    }

                    "cancelPeriodicBackup" -> {
                        workManager.cancelUniqueWork(CameraBackupWorker.UNIQUE_PERIODIC_WORK)
                        workManager.cancelUniqueWork(CameraBackupWorker.UNIQUE_IMMEDIATE_WORK)
                        result.success(true)
                    }

                    "configureSyncCredentials" -> {
                        val hubUrl = call.argument<String>("hubUrl")?.trim()
                        val authToken = call.argument<String>("authToken")?.trim()
                        val targetRootId = call.argument<String>("targetRootId")?.trim()
                        val editor = prefs.edit()
                        if (!hubUrl.isNullOrBlank()) {
                            editor.putString(CameraBackupWorker.KEY_HUB_URL, hubUrl)
                        }
                        if (authToken.isNullOrBlank()) {
                            editor.remove(CameraBackupWorker.KEY_AUTH_TOKEN)
                        } else {
                            editor.putString(CameraBackupWorker.KEY_AUTH_TOKEN, authToken)
                        }
                        if (!targetRootId.isNullOrBlank()) {
                            editor.putString(CameraBackupWorker.KEY_TARGET_ROOT_ID, targetRootId)
                        }
                        editor.apply()
                        result.success(true)
                    }

                    "scanCameraRoll" -> {
                        val sinceEpochMs = (call.argument<Number>("sinceEpochMs")?.toLong()) ?: 0L
                        val limit = (call.argument<Int>("limit") ?: 100).coerceIn(1, 500)
                        val assets = CameraBackupWorker.scanMediaStore(
                            context = applicationContext,
                            sinceEpochMs = sinceEpochMs,
                            limit = limit
                        )
                        val mapped = assets.map { asset ->
                            mapOf(
                                "id" to asset.id,
                                "name" to asset.name,
                                "contentUri" to asset.contentUri,
                                "mimeType" to asset.mimeType,
                                "sizeBytes" to asset.sizeBytes,
                                "modifiedEpochMs" to asset.modifiedEpochMs,
                                "relativePath" to asset.relativePath
                            )
                        }
                        result.success(mapped)
                    }

                    "readMediaAssetBytes" -> {
                        val contentUri = call.argument<String>("contentUri")
                        val maxBytes = (call.argument<Number>("maxBytes")?.toLong())
                            ?: CameraBackupWorker.MAX_SINGLE_ASSET_BYTES
                        if (contentUri.isNullOrBlank()) {
                            result.success(null)
                        } else {
                            val bytes = CameraBackupWorker.readContentUriBytes(
                                context = applicationContext,
                                contentUri = contentUri,
                                maxBytes = maxBytes
                            )
                            result.success(bytes)
                        }
                    }

                    "pickSafDirectory" -> {
                        if (pendingSafResult != null) {
                            result.error("PICKER_BUSY", "A folder picker is already open", null)
                            return@setMethodCallHandler
                        }
                        pendingSafResult = result
                        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).apply {
                            addFlags(
                                Intent.FLAG_GRANT_READ_URI_PERMISSION or
                                    Intent.FLAG_GRANT_WRITE_URI_PERMISSION or
                                    Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION
                            )
                        }
                        @Suppress("DEPRECATION")
                        startActivityForResult(intent, REQUEST_CODE_SAF_TREE)
                    }

                    "pickDocumentFile" -> {
                        if (pendingDocResult != null) {
                            result.error("PICKER_BUSY", "A file picker is already open", null)
                            return@setMethodCallHandler
                        }
                        pendingDocResult = result
                        pendingDocMaxBytes = (call.argument<Number>("maxBytes")?.toLong())
                            ?: CameraBackupWorker.MAX_SINGLE_ASSET_BYTES
                        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                            addCategory(Intent.CATEGORY_OPENABLE)
                            type = "*/*"
                        }
                        @Suppress("DEPRECATION")
                        startActivityForResult(intent, REQUEST_CODE_OPEN_DOCUMENT)
                    }

                    "getBackgroundCapabilities" -> {
                        result.success(
                            mapOf(
                                "platform" to "android",
                                "scheduler" to "WorkManager",
                                "minPeriodicIntervalMinutes" to 15,
                                "discretionaryOsScheduling" to true,
                                "supportsAlwaysOnServer" to false,
                                "supportsSafFolders" to true,
                                "notes" to "Android WorkManager enforces a 15-minute minimum periodic interval and Doze/App Standby throttling. Persistent always-on hosting is not guaranteed on mobile."
                            )
                        )
                    }

                    else -> result.notImplemented()
                }
            }
    }

    @Suppress("DEPRECATION")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode == REQUEST_CODE_OPEN_DOCUMENT) {
            val callback = pendingDocResult
            pendingDocResult = null
            if (callback == null) return
            if (resultCode != Activity.RESULT_OK || data?.data == null) {
                callback.success(null)
                return
            }
            val uri = data.data!!
            val bytes = CameraBackupWorker.readContentUriBytes(
                context = applicationContext,
                contentUri = uri.toString(),
                maxBytes = pendingDocMaxBytes
            )
            if (bytes == null) {
                callback.success(null)
                return
            }
            var displayName = uri.lastPathSegment ?: "upload.bin"
            contentResolver.query(
                uri,
                arrayOf(android.provider.OpenableColumns.DISPLAY_NAME),
                null,
                null,
                null
            )?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val idx = cursor.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME)
                    if (idx >= 0) {
                        displayName = cursor.getString(idx) ?: displayName
                    }
                }
            }
            callback.success(
                mapOf(
                    "uri" to uri.toString(),
                    "name" to displayName,
                    "mimeType" to (contentResolver.getType(uri) ?: "application/octet-stream"),
                    "bytes" to bytes
                )
            )
            return
        }
        if (requestCode != REQUEST_CODE_SAF_TREE) return

        val callback = pendingSafResult
        pendingSafResult = null
        if (callback == null) return

        if (resultCode != Activity.RESULT_OK || data?.data == null) {
            callback.success(null)
            return
        }

        val treeUri = data.data!!
        val takeFlags = data.flags and (
            Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
            )
        try {
            contentResolver.takePersistableUriPermission(treeUri, takeFlags)
        } catch (_: SecurityException) {
            // Some SAF providers only grant read permission.
            try {
                contentResolver.takePersistableUriPermission(
                    treeUri,
                    Intent.FLAG_GRANT_READ_URI_PERMISSION
                )
            } catch (_: SecurityException) {
            }
        }

        val prefs = applicationContext.getSharedPreferences(
            CameraBackupWorker.PREFS_NAME,
            Context.MODE_PRIVATE
        )
        val existing = prefs.getStringSet(CameraBackupWorker.KEY_PERSISTED_SAF_URIS, emptySet())
            ?.toMutableSet() ?: mutableSetOf()
        existing.add(treeUri.toString())
        prefs.edit().putStringSet(CameraBackupWorker.KEY_PERSISTED_SAF_URIS, existing).apply()

        callback.success(
            mapOf(
                "uri" to treeUri.toString(),
                "displayName" to (treeUri.lastPathSegment ?: "Selected Folder")
            )
        )
    }
}
