<script lang="ts">
	import Button from '$lib/components/Button.svelte';
	import Input from '$lib/components/Input.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import { focusTrap } from '$lib/actions/focusTrap';
	import { storage } from '$lib/stores/storage.svelte';
	import { storageApi } from '$lib/api/storage';
	import { auth } from '$lib/stores/auth.svelte';
	import type { HostBrowseResponse, StorageAccessMode, StorageClass } from '$lib/types/storage';

	interface Props {
		isOpen: boolean;
		onClose: () => void;
		onSuccess?: () => void;
		onOpenLogin?: () => void;
	}

	let { isOpen, onClose, onSuccess, onOpenLogin }: Props = $props();

	let name = $state('');
	let path = $state('');
	let storageClass = $state<StorageClass>('LocalDisk');
	let accessMode = $state<StorageAccessMode>('ReadWrite');
	let quotaGbString = $state('');
	let versioningEnabled = $state(true);
	let isSubmitting = $state(false);
	let errorMessage = $state<string | null>(null);

	// Visual Host Drive & Folder Picker state
	let showFolderBrowser = $state(true);
	let browseLoading = $state(false);
	let browseError = $state<string | null>(null);
	let browseData = $state<HostBrowseResponse | null>(null);

	// Inline Auth State (if user is not yet Admin)
	let authGateMode = $state<'login' | 'bootstrap'>('login');
	let loginUsername = $state('admin');
	let loginPassword = $state('');
	let isLoggingIn = $state(false);
	let inlineToken = $state('');
	let inlineUsername = $state('admin');
	let inlinePassword = $state('');
	let isRedeemingToken = $state(false);
	let tokenSuccessMessage = $state<string | null>(null);

	$effect(() => {
		if (isOpen) {
			errorMessage = null;
			authGateMode = auth.bootstrapPending ? 'bootstrap' : 'login';
			if (auth.isAdmin && !browseData) {
				void loadHostDirectory();
			}
		}
	});

	async function loadHostDirectory(targetPath?: string) {
		browseLoading = true;
		browseError = null;
		try {
			browseData = await storageApi.browseHost(targetPath);
		} catch (err: any) {
			browseError = err?.message || 'Unable to list host folders';
		} finally {
			browseLoading = false;
		}
	}

	function selectFolderPath(selectedPath: string, suggestedLabel?: string) {
		path = selectedPath;
		if (!name.trim()) {
			const cleanSegments = selectedPath.replace(/[\\/]+$/, '').split(/[\\/]/).filter(Boolean);
			const tail = cleanSegments[cleanSegments.length - 1];
			name = suggestedLabel || tail || 'Media Library';
		}
	}

	// Client-side forbidden path detection mirroring containment.rs
	let isPathSuspicious = $derived.by(() => {
		const p = path.trim().toLowerCase();
		if (!p) return false;
		const forbidden = [
			'c:\\windows',
			'c:\\program files',
			'c:\\program files (x86)',
			'c:\\winnt',
			'/etc',
			'/usr',
			'/bin',
			'/sbin',
			'/lib',
			'/lib64',
			'/boot',
			'/dev',
			'/proc',
			'/sys',
			'/system',
			'/library',
			'c:\\',
			'/'
		];
		return forbidden.some((f) => p === f || p.startsWith(f + '\\') || p.startsWith(f + '/'));
	});

	function applyPreset(presetPath: string, presetName: string, presetClass: StorageClass) {
		path = presetPath;
		if (!name.trim()) {
			name = presetName;
		}
		storageClass = presetClass;
	}

	async function handleInlineLogin(e: Event) {
		e.preventDefault();
		if (!loginUsername.trim() || !loginPassword) {
			errorMessage = 'Please enter both admin username and password';
			return;
		}
		isLoggingIn = true;
		errorMessage = null;
		try {
			await auth.login({
				username: loginUsername.trim(),
				password: loginPassword
			});
			tokenSuccessMessage = 'Signed in as Administrator! You may now enroll storage roots.';
		} catch (err: any) {
			errorMessage = err.message || 'Sign in failed. Verify your admin username and password.';
		} finally {
			isLoggingIn = false;
		}
	}

	async function handleInlineRedeem(e: Event) {
		e.preventDefault();
		if (!inlineToken.trim()) {
			errorMessage = 'Please enter your bootstrap setup token';
			return;
		}
		if (inlinePassword.length < 8) {
			errorMessage = 'Admin password must be at least 8 characters long';
			return;
		}

		isRedeemingToken = true;
		errorMessage = null;

		try {
			await auth.bootstrap({
				token: inlineToken.trim(),
				username: inlineUsername.trim() || 'admin',
				password: inlinePassword,
				profile_name: 'Administrator'
			});
			tokenSuccessMessage = 'Administrator authorization verified! You may now enroll storage roots.';
		} catch (err: any) {
			const msg = err?.message || 'Setup token redemption failed. Token may be expired or already used.';
			if (msg.toLowerCase().includes('already been completed')) {
				authGateMode = 'login';
				loginUsername = inlineUsername.trim() || 'admin';
				errorMessage = 'Setup bootstrap was already completed on this host. Please sign in below with your existing admin account.';
			} else {
				errorMessage = msg;
			}
		} finally {
			isRedeemingToken = false;
		}
	}

	async function handleSubmit(e: Event) {
		e.preventDefault();
		if (!name.trim() || !path.trim()) {
			errorMessage = 'Name and directory path are required';
			return;
		}

		isSubmitting = true;
		errorMessage = null;

		try {
			const parsedQuota = parseFloat(quotaGbString);
			const quotaBytes = !isNaN(parsedQuota) && parsedQuota > 0 ? Math.round(parsedQuota * 1024 * 1024 * 1024) : null;
			await storage.enrollRoot({
				name: name.trim(),
				path: path.trim(),
				storage_class: storageClass,
				access_mode: accessMode,
				quota_bytes: quotaBytes,
				versioning_enabled: versioningEnabled
			});

			// Reset form
			name = '';
			path = '';
			quotaGbString = '';
			versioningEnabled = true;
			onSuccess?.();
			onClose();
		} catch (err: any) {
			errorMessage = err.message || 'Failed to enroll storage root';
		} finally {
			isSubmitting = false;
		}
	}
</script>

{#if isOpen}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-in fade-in duration-200"
		role="dialog"
		aria-modal="true"
		aria-label="Enroll Storage Root"
		use:focusTrap={{ onClose }}
	>
		<div class="relative w-full max-w-xl rounded-2xl border border-edge bg-surface shadow-2xl overflow-hidden flex flex-col">
			<!-- Modal Header -->
			<div class="flex items-center justify-between p-6 border-b border-edge bg-surface-inset">
				<div class="flex items-center gap-3">
					<div class="w-10 h-10 rounded-xl bg-emerald-500/10 border border-emerald-500/25 flex items-center justify-center text-emerald-700 dark:text-emerald-400">
						<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v16m8-8H4" />
						</svg>
					</div>
					<div class="flex flex-col">
						<h3 class="text-base font-bold text-ink tracking-tight">Enroll Storage Device Root</h3>
						<span class="text-xs text-ink-muted">Directory containment &amp; VFS volume enrollment</span>
					</div>
				</div>

				<button
					type="button"
					onclick={onClose}
					aria-label="Close dialog"
					class="p-1.5 rounded-lg text-ink-muted hover:text-ink hover:bg-surface-elevated transition-colors"
				>
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
					</svg>
				</button>
			</div>

			<!-- Error / Success Alert -->
			{#if errorMessage}
				<div class="mx-6 mt-5 p-3.5 rounded-xl border border-red-500/35 bg-red-500/10 text-xs text-red-700 dark:text-red-300 flex items-start gap-2.5">
					<svg class="w-4 h-4 text-status-danger flex-shrink-0 mt-0.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 8v4m0 4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
					</svg>
					<span class="leading-relaxed">{errorMessage}</span>
				</div>
			{/if}

			{#if tokenSuccessMessage}
				<div class="mx-6 mt-5 p-3.5 rounded-xl border border-emerald-500/35 bg-emerald-500/10 text-xs text-emerald-700 dark:text-emerald-300 flex items-start gap-2.5">
					<svg class="w-4 h-4 text-status-success flex-shrink-0 mt-0.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5 13l4 4L19 7" />
					</svg>
					<span class="leading-relaxed">{tokenSuccessMessage}</span>
				</div>
			{/if}

			<!-- Unauthenticated Admin Gate -->
			{#if !auth.isAdmin}
				<div class="p-4 sm:p-6 flex flex-col gap-5 overflow-y-auto max-h-[75dvh]">
					<div class="p-4 rounded-xl border border-amber-500/35 bg-amber-500/10 flex flex-col gap-2 text-xs text-amber-800 dark:text-amber-200">
						<div class="flex items-center gap-2 text-amber-900 dark:text-amber-300 font-bold text-sm">
							<svg class="w-5 h-5 text-status-warning" fill="none" stroke="currentColor" viewBox="0 0 24 24">
								<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z" />
							</svg>
							Host Administrator Authorization Required
						</div>
						<p class="leading-relaxed">
							Enrolling physical drives, USB disks, or NAS folders requires Host Administrator permissions.
							{#if auth.bootstrapPending}
								Redeem the one-time token in <code class="bg-amber-500/20 px-1 py-0.5 rounded font-mono">data/setup_token.txt</code> for first-time setup, or sign in.
							{:else}
								This host is already initialized — sign in with your administrator credentials below to enroll storage roots.
							{/if}
						</p>
					</div>

					<!-- Mode Tabs: Sign In vs First-Time Setup Token -->
					<div class="grid grid-cols-2 gap-2 p-1 rounded-xl bg-surface-inset border border-edge">
						<button
							type="button"
							onclick={() => {
								authGateMode = 'login';
								errorMessage = null;
							}}
							class="py-2 px-3 rounded-lg text-xs font-semibold transition-all {authGateMode === 'login'
								? 'bg-accent text-accent-ink shadow-sm'
								: 'text-ink-muted hover:text-ink'}"
						>
							Sign In (Existing Admin)
						</button>
						<button
							type="button"
							onclick={() => {
								authGateMode = 'bootstrap';
								errorMessage = null;
							}}
							class="py-2 px-3 rounded-lg text-xs font-semibold transition-all {authGateMode === 'bootstrap'
								? 'bg-accent text-accent-ink shadow-sm'
								: 'text-ink-muted hover:text-ink'}"
						>
							First-Time Setup Token
						</button>
					</div>

					{#if authGateMode === 'login'}
						<form onsubmit={handleInlineLogin} class="flex flex-col gap-4">
							<Input
								label="Administrator Username"
								placeholder="admin"
								bind:value={loginUsername}
								required={true}
							/>
							<Input
								label="Password"
								type="password"
								placeholder="Enter administrator password"
								bind:value={loginPassword}
								required={true}
							/>
							<div class="flex items-center justify-between pt-2">
								{#if auth.bootstrapPending}
									<button
										type="button"
										onclick={() => (authGateMode = 'bootstrap')}
										class="text-xs text-accent hover:text-accent-hover underline"
									>
										Need first-time setup? Use token
									</button>
								{:else}
									<span class="text-[11px] text-ink-muted">
										Initial setup already completed on this host.
									</span>
								{/if}

								<Button variant="primary" type="submit" loading={isLoggingIn}>
									Sign In & Continue
								</Button>
							</div>
						</form>
					{:else}
						<form onsubmit={handleInlineRedeem} class="flex flex-col gap-4">
							<Input
								label="Setup Bootstrap Token"
								placeholder="Paste 64-character token from data/setup_token.txt"
								bind:value={inlineToken}
								required={true}
							/>

							<div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
								<Input
									label="Admin Username"
									placeholder="admin"
									bind:value={inlineUsername}
									required={true}
								/>
								<Input
									label="Create Admin Password"
									type="password"
									placeholder="Minimum 8 characters"
									bind:value={inlinePassword}
									required={true}
								/>
							</div>

							<div class="flex items-center justify-between pt-2">
								<button
									type="button"
									onclick={() => (authGateMode = 'login')}
									class="text-xs text-accent hover:text-accent-hover underline"
								>
									Already have an admin account? Sign In
								</button>

								<Button variant="primary" type="submit" loading={isRedeemingToken}>
									Redeem Token & Authorize
								</Button>
							</div>
						</form>
					{/if}
				</div>

			{:else}
				<!-- Authenticated: Enrollment Form -->
				<form onsubmit={handleSubmit} class="p-4 sm:p-6 flex flex-col gap-5 overflow-y-auto max-h-[75dvh]">
					<!-- Root Name -->
					<Input
						label="Volume Display Name"
						placeholder="e.g. Primary 4K Media, External USB 2TB, Family Archive"
						bind:value={name}
						required={true}
					/>

					<!-- Directory Path + Visual Drive & Folder Browser -->
					<div class="flex flex-col gap-2">
						<div class="flex items-end gap-2">
							<div class="flex-1">
								<Input
									label="Host Directory Canonical Path"
									placeholder="e.g. D:\Media (Windows), /mnt/storage (Linux), or /storage (Docker)"
									bind:value={path}
									required={true}
								/>
							</div>
							<Button
								variant="secondary"
								size="sm"
								type="button"
								onclick={() => {
									showFolderBrowser = !showFolderBrowser;
									if (showFolderBrowser && !browseData) {
										void loadHostDirectory();
									}
								}}
							>
								{showFolderBrowser ? 'Hide Browser' : 'Browse Folders'}
							</Button>
						</div>

						{#if showFolderBrowser}
							<div class="rounded-xl border border-edge bg-surface-inset p-3 flex flex-col gap-2.5">
								<div class="flex flex-wrap items-center justify-between gap-2 pb-2 border-b border-edge">
									<div class="flex items-center gap-1.5 min-w-0">
										<button
											type="button"
											onclick={() => void loadHostDirectory()}
											class="px-2 py-1 rounded-md text-[11px] font-semibold bg-surface-elevated border border-edge text-ink-secondary hover:text-ink"
										>
											Drives
										</button>
										{#if browseData?.current_path}
											<button
												type="button"
												onclick={() => void loadHostDirectory(browseData?.parent_path ?? undefined)}
												class="px-2 py-1 rounded-md text-[11px] font-semibold bg-surface-elevated border border-edge text-ink-secondary hover:text-ink"
											>
												↑ Up
											</button>
											<span class="text-[11px] font-mono text-accent truncate" title={browseData.current_path}>
												{browseData.current_path}
											</span>
										{:else}
											<span class="text-[11px] text-ink-muted">Click a drive or library folder below</span>
										{/if}
									</div>
									{#if browseData?.current_path}
										<Button
											type="button"
											variant="primary"
											size="sm"
											disabled={!browseData.can_enroll_current}
											onclick={() => browseData?.current_path && selectFolderPath(browseData.current_path)}
										>
											{browseData.can_enroll_current ? 'Use This Folder' : 'Pick a Subfolder'}
										</Button>
									{/if}
								</div>

								{#if browseLoading}
									<div class="py-4 text-center text-xs text-ink-muted">Loading host folders...</div>
								{:else if browseError}
									<div class="text-xs text-status-danger">{browseError}</div>
								{:else if browseData && browseData.entries.length > 0}
									<div class="max-h-44 overflow-y-auto flex flex-col gap-1 pr-1">
										{#each browseData.entries as entry (entry.path)}
											<div class="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg hover:bg-surface-elevated border border-transparent hover:border-edge transition-colors">
												<button
													type="button"
													onclick={() => void loadHostDirectory(entry.path)}
													class="flex items-center gap-2 text-left min-w-0 flex-1"
												>
													<span class="text-xs {entry.is_drive_root ? 'text-accent' : 'text-amber-400'}">
														{entry.is_drive_root ? '💽' : '📁'}
													</span>
													<span class="text-xs text-ink font-medium truncate">{entry.name}</span>
													{#if entry.is_forbidden}
														<Badge variant="warning" size="sm">Open Folder</Badge>
													{/if}
												</button>
												{#if !entry.is_forbidden}
													<button
														type="button"
														onclick={() => selectFolderPath(entry.path, entry.name.replace(/^(User|Home)\s+/, ''))}
														class="px-2 py-0.5 rounded text-[11px] font-semibold bg-accent/15 text-accent hover:bg-accent hover:text-accent-ink transition-colors"
													>
														Select
													</button>
												{/if}
											</div>
										{/each}
									</div>
								{:else}
									<div class="py-3 text-center text-xs text-ink-muted">No subfolders inside this directory. Click "Use This Folder" above to select it.</div>
								{/if}
							</div>
						{/if}

						<!-- Quick-Fill Presets -->
						<div class="flex flex-col gap-1.5 pt-1">
							<span class="text-[11px] font-medium text-ink-muted">Quick-Fill Directory Presets:</span>
							<div class="flex flex-wrap items-center gap-1.5">
								<button
									type="button"
									onclick={() => applyPreset('/storage', 'Container /storage Volume', 'LocalDisk')}
									class="px-2.5 py-1 rounded-md text-[11px] font-mono bg-surface-elevated text-accent hover:bg-surface-inset hover:text-ink border border-edge transition-colors"
								>
									Docker: /storage
								</button>
								<button
									type="button"
									onclick={() => applyPreset('D:\\Media', 'Windows D: Media Vault', 'LocalDisk')}
									class="px-2.5 py-1 rounded-md text-[11px] font-mono bg-surface-elevated text-accent hover:bg-surface-inset hover:text-ink border border-edge transition-colors"
								>
									Windows: D:\Media
								</button>
								<button
									type="button"
									onclick={() => applyPreset('E:\\Movies', 'Windows E: Movies Drive', 'LocalDisk')}
									class="px-2.5 py-1 rounded-md text-[11px] font-mono bg-surface-elevated text-accent hover:bg-surface-inset hover:text-ink border border-edge transition-colors"
								>
									Windows: E:\Movies
								</button>
								<button
									type="button"
									onclick={() => applyPreset('F:\\', 'External USB Drive', 'RemovableUsb')}
									class="px-2.5 py-1 rounded-md text-[11px] font-mono bg-surface-elevated text-accent hover:bg-surface-inset hover:text-ink border border-edge transition-colors"
								>
									USB: F:\
								</button>
								<button
									type="button"
									onclick={() => applyPreset('/mnt/storage', 'Linux Storage Mount', 'LocalDisk')}
									class="px-2.5 py-1 rounded-md text-[11px] font-mono bg-surface-elevated text-accent hover:bg-surface-inset hover:text-ink border border-edge transition-colors"
								>
									Linux: /mnt/storage
								</button>
								<button
									type="button"
									onclick={() => applyPreset('/media/external', 'Linux USB Mount', 'RemovableUsb')}
									class="px-2.5 py-1 rounded-md text-[11px] font-mono bg-surface-elevated text-accent hover:bg-surface-inset hover:text-ink border border-edge transition-colors"
								>
									Linux: /media/external
								</button>
							</div>
						</div>

						<div class="flex items-center justify-between text-[11px] text-ink-muted px-1 pt-1">
							<span>Must be an existing canonical directory accessible to the UMH host process.</span>
							{#if isPathSuspicious}
								<Badge variant="danger" size="sm">
									Forbidden OS Path Warning
								</Badge>
							{/if}
						</div>

						{#if isPathSuspicious}
							<div class="p-2.5 rounded-lg border border-amber-500/35 bg-amber-500/10 text-[11px] text-amber-800 dark:text-amber-300 leading-relaxed">
								Warning: This path resides in operating system root territory. The backend StorageSandbox will reject enrollment to protect system integrity.
							</div>
						{/if}
					</div>

					<!-- Storage Class & Access Mode Grid -->
					<div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
						<!-- Storage Class -->
						<div class="flex flex-col gap-1.5">
							<label for="storage-class-select" class="text-xs font-medium text-ink-secondary">
								Storage Device Classification
							</label>
							<select
								id="storage-class-select"
								bind:value={storageClass}
								class="w-full px-3.5 py-2.5 rounded-xl bg-surface-elevated border border-edge text-xs text-ink focus:outline-none focus:border-accent focus:ring-1 focus:ring-accent"
							>
								<option value="LocalDisk">Local Disk (HDD / SATA SSD)</option>
								<option value="FastNvme">Fast NVMe SSD (High IOPS Cache)</option>
								<option value="RemovableUsb">Removable USB Drive / Flash Storage</option>
								<option value="NetworkShare">Network Share (NAS / SMB / NFS)</option>
								<option value="OpticalMedia">Optical Media (CD / DVD / Blu-ray)</option>
								<option value="EphemeralScratch">Ephemeral Scratch Space</option>
							</select>
						</div>

						<!-- Access Mode -->
						<div class="flex flex-col gap-1.5">
							<label for="access-mode-select" class="text-xs font-medium text-ink-secondary">
								Access Permission Mode
							</label>
							<select
								id="access-mode-select"
								bind:value={accessMode}
								class="w-full px-3.5 py-2.5 rounded-xl bg-surface-elevated border border-edge text-xs text-ink focus:outline-none focus:border-accent focus:ring-1 focus:ring-accent"
							>
								<option value="ReadWrite">Read-Write (Standard Library Access)</option>
								<option value="ReadOnly">Read-Only Lock (Hardware / Safety Immutable)</option>
							</select>
						</div>
					</div>

					<!-- Quota Cap (Optional) -->
					<div class="flex flex-col gap-1.5">
						<Input
							label="Storage Quota Cap (Optional GB)"
							type="number"
							placeholder="Leave blank for full physical disk capacity"
							bind:value={quotaGbString}
						/>
						<span class="text-[11px] text-ink-muted px-1">
							When set, writes exceeding this quota ceiling will be blocked by VFS quota enforcement.
						</span>
					</div>

					<!-- Versioning Archival Toggle (AMB-03) -->
					<div class="p-3.5 rounded-xl border border-edge bg-surface-inset flex items-start justify-between gap-3">
						<div class="flex flex-col gap-0.5">
							<span class="text-xs font-semibold text-ink">Historical Versioning (.umh-versions)</span>
							<span class="text-[11px] text-ink-muted leading-relaxed">
								Retain delta revisions of overwritten files in a hidden directory for zero-data-loss rollback safety.
							</span>
						</div>
						<input
							type="checkbox"
							aria-label="Enable historical versioning (.umh-versions)"
							bind:checked={versioningEnabled}
							class="w-4 h-4 rounded mt-1 text-accent bg-surface-elevated border-edge focus:ring-accent"
						/>
					</div>

					<!-- Form Actions -->
					<div class="flex items-center justify-end gap-3 pt-2 border-t border-edge">
						<Button variant="ghost" onclick={onClose} disabled={isSubmitting}>
							Cancel
						</Button>
						<Button variant="primary" type="submit" loading={isSubmitting}>
							Enroll Storage Device
						</Button>
					</div>
				</form>
			{/if}
		</div>
	</div>
{/if}
