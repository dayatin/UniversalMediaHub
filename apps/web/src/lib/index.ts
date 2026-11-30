// Core Design System Components
export { default as Button } from './components/Button.svelte';
export { default as Card } from './components/Card.svelte';
export { default as Badge } from './components/Badge.svelte';
export { default as Input } from './components/Input.svelte';
export { default as Header } from './components/Header.svelte';
export { default as Sidebar } from './components/Sidebar.svelte';
export { default as Shell } from './components/Shell.svelte';
export { default as CommandPalette } from './components/CommandPalette.svelte';
export { default as Toast } from './components/Toast.svelte';

// Auth Components
export { default as LoginForm } from './components/auth/LoginForm.svelte';
export { default as BootstrapWizard } from './components/auth/BootstrapWizard.svelte';
export { default as ProfileSwitcher } from './components/auth/ProfileSwitcher.svelte';
export { default as PinModal } from './components/auth/PinModal.svelte';

// Storage Studio Components
export { default as StorageStudio } from './components/storage/StorageStudio.svelte';
export { default as StorageStatusBadge } from './components/storage/StorageStatusBadge.svelte';
export { default as StorageTelemetryGauges } from './components/storage/StorageTelemetryGauges.svelte';
export { default as EnrollRootModal } from './components/storage/EnrollRootModal.svelte';
export { default as EditRootModal } from './components/storage/EditRootModal.svelte';

// Universal Remote Files Components
export { default as FileExplorer } from './components/files/FileExplorer.svelte';
export { default as UploadDropzone } from './components/files/UploadDropzone.svelte';
export { default as FileMetadataModal } from './components/files/FileMetadataModal.svelte';
export { default as FileVersionsModal } from './components/files/FileVersionsModal.svelte';
export { default as CreateFolderModal } from './components/files/CreateFolderModal.svelte';
export { default as RenameFileModal } from './components/files/RenameFileModal.svelte';

// Media Library Components
export { default as MediaDashboard } from './components/media/MediaDashboard.svelte';
export { default as PosterCard } from './components/media/PosterCard.svelte';
export { default as MediaScannerModal } from './components/media/MediaScannerModal.svelte';

// Video Player Components
export { default as VideoPlayer } from './components/player/VideoPlayer.svelte';

// Admin Console Components
export { default as AdminConsole } from './components/admin/AdminConsole.svelte';

// Device Pairing Components
export { default as PairingModal } from './components/pairing/PairingModal.svelte';

// API Clients & Stores
export { api, ApiClientError } from './api/client';
export { authApi } from './api/auth';
export { systemApi } from './api/system';
export { storageApi } from './api/storage';
export { filesApi } from './api/files';
export { mediaApi } from './api/media';
export { streamingApi } from './api/streaming';
export { adminApi } from './api/admin';
export { pairingApi } from './api/pairing';
export { wsClient } from './api/ws';
export { auth } from './stores/auth.svelte';
export { toast } from './stores/toast.svelte';
export { storage, formatBytes } from './stores/storage.svelte';
export { files } from './stores/files.svelte';
export { mediaStore } from './stores/media.svelte';
export { playerStore } from './stores/player.svelte';
export { adminStore } from './stores/admin.svelte';
export { pairingStore } from './stores/pairing.svelte';

// Types
export * from './types/auth';
export * from './types/system';
export * from './types/events';
export * from './types/storage';
export * from './types/files';
export * from './types/media';
export * from './types/streaming';
export * from './types/admin';
export * from './types/pairing';
