import BackgroundTasks
import Flutter
import Photos
import Security
import UIKit
import UniformTypeIdentifiers

@main
@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate, UIDocumentPickerDelegate {
  private let backupTaskIdentifier = "com.umh.mobile.cameraBackup"
  private let backupChannelName = "com.umh.mobile/background_backup"
  private let prefsWifiOnlyKey = "umh_backup_wifi_only"
  private let prefsRootKey = "umh_backup_root_id"
  private let prefsHubUrlKey = "umh_backup_hub_url"
  private let prefsLastBgEpochKey = "umh_backup_last_bg_epoch"
  private let prefsUploadedIdsKey = "umh_backup_uploaded_ids"
  private let keychainService = "com.umh.mobile.backup"
  private let keychainAccount = "hub_auth_token"

  private var pendingDocumentResult: FlutterResult?
  private var pendingDocumentIsFile = false
  private var pendingDocumentMaxBytes = 128 * 1024 * 1024

  override func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
  ) -> Bool {
    if #available(iOS 13.0, *) {
      BGTaskScheduler.shared.register(
        forTaskWithIdentifier: backupTaskIdentifier,
        using: nil
      ) { task in
        self.handleCameraBackupTask(task: task)
      }
    }
    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
  }

  func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
    GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)

    let channel = FlutterMethodChannel(
      name: backupChannelName,
      binaryMessenger: engineBridge.applicationRegistrar.messenger()
    )
    channel.setMethodCallHandler { [weak self] call, result in
      guard let self = self else {
        result(false)
        return
      }
      let args = call.arguments as? [String: Any]
      switch call.method {
      case "schedulePeriodicBackup":
        let wifiOnly = (args?["wifiOnly"] as? Bool) ?? true
        let targetRootId = (args?["targetRootId"] as? String) ?? "camera-roll"
        let intervalMinutes = max(15, (args?["intervalMinutes"] as? Int) ?? 360)
        UserDefaults.standard.set(wifiOnly, forKey: self.prefsWifiOnlyKey)
        UserDefaults.standard.set(targetRootId, forKey: self.prefsRootKey)
        result(self.scheduleBackgroundTask(earliestSeconds: Double(intervalMinutes * 60)))

      case "scheduleImmediateBackup":
        let wifiOnly = (args?["wifiOnly"] as? Bool) ?? true
        let targetRootId = (args?["targetRootId"] as? String) ?? "camera-roll"
        UserDefaults.standard.set(wifiOnly, forKey: self.prefsWifiOnlyKey)
        UserDefaults.standard.set(targetRootId, forKey: self.prefsRootKey)
        result(self.scheduleBackgroundTask(earliestSeconds: 30.0))

      case "cancelPeriodicBackup":
        if #available(iOS 13.0, *) {
          BGTaskScheduler.shared.cancel(taskRequestWithIdentifier: self.backupTaskIdentifier)
          result(true)
        } else {
          result(false)
        }

      case "configureSyncCredentials":
        if let hubUrl = (args?["hubUrl"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines),
           !hubUrl.isEmpty {
          UserDefaults.standard.set(hubUrl, forKey: self.prefsHubUrlKey)
        }
        if let targetRootId = (args?["targetRootId"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines),
           !targetRootId.isEmpty {
          UserDefaults.standard.set(targetRootId, forKey: self.prefsRootKey)
        }
        let authToken = (args?["authToken"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines)
        self.saveKeychainToken(authToken)
        result(true)

      case "scanCameraRoll":
        let sinceEpochMs = (args?["sinceEpochMs"] as? NSNumber)?.doubleValue ?? 0.0
        let limit = min(max((args?["limit"] as? Int) ?? 100, 1), 500)
        self.scanPhotoLibrary(sinceEpochMs: sinceEpochMs, limit: limit, completion: result)

      case "readMediaAssetBytes":
        guard let assetId = args?["contentUri"] as? String, !assetId.isEmpty else {
          result(nil)
          return
        }
        let maxBytes = (args?["maxBytes"] as? NSNumber)?.intValue ?? (128 * 1024 * 1024)
        self.readPhotoAssetBytes(localIdentifier: assetId, maxBytes: maxBytes, completion: result)

      case "pickSafDirectory":
        self.presentFolderDocumentPicker(result: result)

      case "pickDocumentFile":
        let maxBytes = (args?["maxBytes"] as? NSNumber)?.intValue ?? (128 * 1024 * 1024)
        self.presentFileDocumentPicker(maxBytes: maxBytes, result: result)

      case "getBackgroundCapabilities":
        result([
          "platform": "ios",
          "scheduler": "BGProcessingTask",
          "minPeriodicIntervalMinutes": 15,
          "discretionaryOsScheduling": true,
          "supportsAlwaysOnServer": false,
          "supportsSafFolders": true,
          "notes": "iOS BGProcessingTask execution is strictly discretionary and bounded by OS battery/thermal heuristics. Always-on background hosting is not supported on iOS."
        ])

      default:
        result(FlutterMethodNotImplemented)
      }
    }
  }

  // MARK: - Keychain Token Storage

  private func saveKeychainToken(_ token: String?) {
    let deleteQuery: [String: Any] = [
      kSecClass as String: kSecClassGenericPassword,
      kSecAttrService as String: keychainService,
      kSecAttrAccount as String: keychainAccount
    ]
    SecItemDelete(deleteQuery as CFDictionary)

    guard let token = token, !token.isEmpty, let data = token.data(using: .utf8) else {
      return
    }
    let addQuery: [String: Any] = [
      kSecClass as String: kSecClassGenericPassword,
      kSecAttrService as String: keychainService,
      kSecAttrAccount as String: keychainAccount,
      kSecValueData as String: data,
      kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
    ]
    SecItemAdd(addQuery as CFDictionary, nil)
  }

  private func readKeychainToken() -> String? {
    let query: [String: Any] = [
      kSecClass as String: kSecClassGenericPassword,
      kSecAttrService as String: keychainService,
      kSecAttrAccount as String: keychainAccount,
      kSecReturnData as String: true,
      kSecMatchLimit as String: kSecMatchLimitOne
    ]
    var item: CFTypeRef?
    guard SecItemCopyMatching(query as CFDictionary, &item) == errSecSuccess,
          let data = item as? Data,
          let token = String(data: data, encoding: .utf8),
          !token.isEmpty else {
      return nil
    }
    return token
  }

  // MARK: - PhotoKit Scanning & Reading

  private func isPhotoLibraryAuthorized() -> Bool {
    if #available(iOS 14, *) {
      let status = PHPhotoLibrary.authorizationStatus(for: .readWrite)
      return status == .authorized || status == .limited
    } else {
      return PHPhotoLibrary.authorizationStatus() == .authorized
    }
  }

  private func scanPhotoLibrary(
    sinceEpochMs: Double,
    limit: Int,
    completion: @escaping FlutterResult
  ) {
    guard isPhotoLibraryAuthorized() else {
      completion([[String: Any]]())
      return
    }
    DispatchQueue.global(qos: .userInitiated).async {
      let items = self.fetchPhotoAssets(sinceEpochMs: sinceEpochMs, limit: limit)
      DispatchQueue.main.async {
        completion(items)
      }
    }
  }

  private func fetchPhotoAssets(sinceEpochMs: Double, limit: Int) -> [[String: Any]] {
    let options = PHFetchOptions()
    options.sortDescriptors = [NSSortDescriptor(key: "modificationDate", ascending: true)]
    if sinceEpochMs > 0 {
      let sinceDate = Date(timeIntervalSince1970: sinceEpochMs / 1000.0)
      options.predicate = NSPredicate(format: "modificationDate >= %@", sinceDate as NSDate)
    }

    let fetchResult = PHAsset.fetchAssets(with: options)
    var items: [[String: Any]] = []
    fetchResult.enumerateObjects { asset, _, stop in
      if items.count >= limit {
        stop.pointee = true
        return
      }
      if asset.mediaType != .image && asset.mediaType != .video {
        return
      }
      let resources = PHAssetResource.assetResources(for: asset)
      guard let primary = resources.first else { return }
      let sizeBytes = (primary.value(forKey: "fileSize") as? NSNumber)?.int64Value ?? 0
      let modMs = Int64(((asset.modificationDate ?? asset.creationDate ?? Date()).timeIntervalSince1970) * 1000.0)
      let mime = asset.mediaType == .video ? "video/mp4" : "image/jpeg"
      items.append([
        "id": asset.localIdentifier,
        "name": primary.originalFilename,
        "contentUri": asset.localIdentifier,
        "mimeType": mime,
        "sizeBytes": sizeBytes,
        "modifiedEpochMs": modMs,
        "relativePath": "CameraRoll"
      ])
    }
    return items
  }

  private func readPhotoAssetBytes(
    localIdentifier: String,
    maxBytes: Int,
    completion: @escaping FlutterResult
  ) {
    guard isPhotoLibraryAuthorized() else {
      completion(nil)
      return
    }
    let assets = PHAsset.fetchAssets(withLocalIdentifiers: [localIdentifier], options: nil)
    guard let asset = assets.firstObject,
          let primary = PHAssetResource.assetResources(for: asset).first else {
      completion(nil)
      return
    }

    let options = PHAssetResourceRequestOptions()
    options.isNetworkAccessAllowed = false // Avoid surprise iCloud cellular downloads
    var buffer = Data()
    var exceeded = false

    PHAssetResourceManager.default().requestData(for: primary, options: options) { chunk in
      if exceeded { return }
      if buffer.count + chunk.count > maxBytes {
        exceeded = true
        buffer.removeAll()
        return
      }
      buffer.append(chunk)
    } completionHandler: { error in
      DispatchQueue.main.async {
        if error != nil || exceeded || buffer.isEmpty {
          completion(nil)
        } else {
          completion(FlutterStandardTypedData(bytes: buffer))
        }
      }
    }
  }

  // MARK: - iOS Document Picker (Folder Access)

  private func presentFolderDocumentPicker(result: @escaping FlutterResult) {
    guard pendingDocumentResult == nil else {
      result(FlutterError(code: "PICKER_BUSY", message: "A folder picker is already open", details: nil))
      return
    }
    guard let rootVc = window?.rootViewController else {
      result(nil)
      return
    }
    pendingDocumentResult = result
    pendingDocumentIsFile = false
    let picker: UIDocumentPickerViewController
    if #available(iOS 14.0, *) {
      picker = UIDocumentPickerViewController(forOpeningContentTypes: [UTType.folder])
    } else {
      picker = UIDocumentPickerViewController(documentTypes: ["public.folder"], in: .open)
    }
    picker.delegate = self
    picker.allowsMultipleSelection = false
    rootVc.present(picker, animated: true)
  }

  private func presentFileDocumentPicker(maxBytes: Int, result: @escaping FlutterResult) {
    guard pendingDocumentResult == nil else {
      result(FlutterError(code: "PICKER_BUSY", message: "A file picker is already open", details: nil))
      return
    }
    guard let rootVc = window?.rootViewController else {
      result(nil)
      return
    }
    pendingDocumentResult = result
    pendingDocumentIsFile = true
    pendingDocumentMaxBytes = maxBytes
    let picker: UIDocumentPickerViewController
    if #available(iOS 14.0, *) {
      picker = UIDocumentPickerViewController(forOpeningContentTypes: [UTType.item])
    } else {
      picker = UIDocumentPickerViewController(documentTypes: ["public.item"], in: .open)
    }
    picker.delegate = self
    picker.allowsMultipleSelection = false
    rootVc.present(picker, animated: true)
  }

  func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
    let callback = pendingDocumentResult
    let isFile = pendingDocumentIsFile
    let maxBytes = pendingDocumentMaxBytes
    pendingDocumentResult = nil
    pendingDocumentIsFile = false
    guard let url = urls.first else {
      callback?(nil)
      return
    }
    let accessed = url.startAccessingSecurityScopedResource()
    defer {
      if accessed {
        url.stopAccessingSecurityScopedResource()
      }
    }
    if isFile {
      guard let data = try? Data(contentsOf: url), data.count <= maxBytes else {
        callback?(nil)
        return
      }
      callback?([
        "uri": url.absoluteString,
        "name": url.lastPathComponent,
        "bytes": FlutterStandardTypedData(bytes: data)
      ])
    } else {
      callback?([
        "uri": url.absoluteString,
        "displayName": url.lastPathComponent
      ])
    }
  }

  func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
    let callback = pendingDocumentResult
    pendingDocumentResult = nil
    callback?(nil)
  }

  // MARK: - BGProcessingTask Scheduling & Execution

  @discardableResult
  private func scheduleBackgroundTask(earliestSeconds: TimeInterval) -> Bool {
    guard #available(iOS 13.0, *) else { return false }
    let request = BGProcessingTaskRequest(identifier: backupTaskIdentifier)
    request.requiresNetworkConnectivity = true
    request.requiresExternalPower = false
    request.earliestBeginDate = Date(timeIntervalSinceNow: earliestSeconds)
    do {
      try BGTaskScheduler.shared.submit(request)
      return true
    } catch {
      return false
    }
  }

  @available(iOS 13.0, *)
  private func handleCameraBackupTask(task: BGTask) {
    scheduleBackgroundTask(earliestSeconds: 6 * 3600)

    let session = URLSession(configuration: .ephemeral)
    var expired = false
    task.expirationHandler = {
      expired = true
      session.invalidateAndCancel()
      task.setTaskCompleted(success: false)
    }

    guard let hubUrl = UserDefaults.standard.string(forKey: prefsHubUrlKey)?
      .trimmingCharacters(in: .whitespacesAndNewlines),
      !hubUrl.isEmpty,
      let authToken = readKeychainToken(),
      isPhotoLibraryAuthorized() else {
      UserDefaults.standard.set(Date().timeIntervalSince1970, forKey: prefsLastBgEpochKey)
      task.setTaskCompleted(success: true)
      return
    }

    let rootId = UserDefaults.standard.string(forKey: prefsRootKey) ?? "camera-roll"
    let lastEpochMs = UserDefaults.standard.double(forKey: prefsLastBgEpochKey) * 1000.0
    var uploadedIds = Set(UserDefaults.standard.stringArray(forKey: prefsUploadedIdsKey) ?? [])

    DispatchQueue.global(qos: .utility).async {
      let assets = self.fetchPhotoAssets(sinceEpochMs: lastEpochMs, limit: 15)
      let trimmedHub = hubUrl.hasSuffix("/") ? String(hubUrl.dropLast()) : hubUrl

      for asset in assets {
        if expired { return }
        guard let assetId = asset["id"] as? String,
              let name = asset["name"] as? String,
              !uploadedIds.contains(assetId) else {
          continue
        }

        let semaphore = DispatchSemaphore(value: 0)
        var assetData: Data?
        self.readPhotoAssetBytes(localIdentifier: assetId, maxBytes: 64 * 1024 * 1024) { raw in
          if let typed = raw as? FlutterStandardTypedData {
            assetData = typed.data
          }
          semaphore.signal()
        }
        semaphore.wait()

        if expired { return }
        guard let bytes = assetData, !bytes.isEmpty else { continue }

        if self.uploadAssetSync(
          session: session,
          hubUrl: trimmedHub,
          authToken: authToken,
          rootId: rootId,
          name: name,
          bytes: bytes
        ) {
          uploadedIds.insert(assetId)
        }
      }

      if !expired {
        UserDefaults.standard.set(Array(uploadedIds.suffix(5000)), forKey: self.prefsUploadedIdsKey)
        UserDefaults.standard.set(Date().timeIntervalSince1970, forKey: self.prefsLastBgEpochKey)
        task.setTaskCompleted(success: true)
      }
    }
  }

  private func uploadAssetSync(
    session: URLSession,
    hubUrl: String,
    authToken: String,
    rootId: String,
    name: String,
    bytes: Data
  ) -> Bool {
    guard let initUrl = URL(string: "\(hubUrl)/api/v1/files/upload/init") else { return false }
    var initReq = URLRequest(url: initUrl)
    initReq.httpMethod = "POST"
    initReq.setValue("Bearer \(authToken)", forHTTPHeaderField: "Authorization")
    initReq.setValue("application/json", forHTTPHeaderField: "Content-Type")
    let initBody: [String: Any] = [
      "root_id": rootId,
      "path": "/MobileBackup/\(name)",
      "total_size_bytes": bytes.count
    ]
    initReq.httpBody = try? JSONSerialization.data(withJSONObject: initBody)

    guard let initData = performSync(session: session, request: initReq),
          let initJson = try? JSONSerialization.jsonObject(with: initData) as? [String: Any],
          let uploadId = initJson["upload_id"] as? String, !uploadId.isEmpty else {
      return false
    }

    let chunkSize = max(16384, (initJson["chunk_size_bytes"] as? Int) ?? 262144)
    var offset = 0
    var chunkIdx = 0
    while offset < bytes.count {
      let end = min(offset + chunkSize, bytes.count)
      let slice = bytes.subdata(in: offset..<end)
      guard let chunkUrl = URL(string: "\(hubUrl)/api/v1/files/upload/\(uploadId)/chunk/\(chunkIdx)") else {
        return false
      }
      var chunkReq = URLRequest(url: chunkUrl)
      chunkReq.httpMethod = "PUT"
      chunkReq.setValue("Bearer \(authToken)", forHTTPHeaderField: "Authorization")
      chunkReq.setValue("application/octet-stream", forHTTPHeaderField: "Content-Type")
      chunkReq.setValue("\(offset)", forHTTPHeaderField: "X-Upload-Offset")
      chunkReq.httpBody = slice
      if performSync(session: session, request: chunkReq) == nil {
        return false
      }
      offset = end
      chunkIdx += 1
    }

    guard let commitUrl = URL(string: "\(hubUrl)/api/v1/files/upload/\(uploadId)/commit") else {
      return false
    }
    var commitReq = URLRequest(url: commitUrl)
    commitReq.httpMethod = "POST"
    commitReq.setValue("Bearer \(authToken)", forHTTPHeaderField: "Authorization")
    commitReq.setValue("application/json", forHTTPHeaderField: "Content-Type")
    commitReq.httpBody = Data("{}".utf8)
    return performSync(session: session, request: commitReq) != nil
  }

  private func performSync(session: URLSession, request: URLRequest) -> Data? {
    let sem = DispatchSemaphore(value: 0)
    var resultData: Data?
    let task = session.dataTask(with: request) { data, response, error in
      if error == nil, let http = response as? HTTPURLResponse, (200...299).contains(http.statusCode) {
        resultData = data ?? Data()
      }
      sem.signal()
    }
    task.resume()
    sem.wait()
    return resultData
  }
}
