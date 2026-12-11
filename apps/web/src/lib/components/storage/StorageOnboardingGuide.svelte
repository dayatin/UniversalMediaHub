<script lang="ts">
	import Button from '$lib/components/Button.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import Card from '$lib/components/Card.svelte';
	import { auth } from '$lib/stores/auth.svelte';

	interface Props {
		onOpenEnroll: () => void;
		onOpenBootstrap?: () => void;
		onOpenLogin?: () => void;
	}

	let { onOpenEnroll, onOpenBootstrap, onOpenLogin }: Props = $props();

	let activePlatform = $state<'windows' | 'linux' | 'docker' | 'nas' | 'cloud' | 'federation'>('windows');
	let isCollapsed = $state(false);
</script>

<Card class="flex flex-col gap-5 border-accent/35 bg-surface p-6 shadow-xl relative overflow-hidden">
	<!-- Accent blur background -->
	<div class="absolute -right-16 -top-16 w-60 h-60 rounded-full bg-accent/10 blur-3xl pointer-events-none"></div>

	<!-- Header / Toggle -->
	<div class="flex flex-col sm:flex-row items-start sm:items-center justify-between gap-3 relative z-10">
		<div class="flex items-center gap-3">
			<div class="w-10 h-10 rounded-xl bg-accent/15 border border-accent/35 flex items-center justify-center text-accent">
				<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 6.253v13m0-13C10.832 5.477 9.246 5 7.5 5S4.168 5.477 3 6.253v13C4.168 18.477 5.754 18 7.5 18s3.332.477 4.5 1.253m0-13C13.168 5.477 14.754 5 16.5 5c1.747 0 3.332.477 4.5 1.253v13C19.832 18.477 18.247 18 16.5 18c-1.746 0-3.332.477-4.5 1.253" />
				</svg>
			</div>
			<div>
				<div class="flex items-center gap-2">
					<h3 class="text-lg font-bold text-ink tracking-tight">Storage Device Onboarding & Setup Guide</h3>
					<Badge variant="info">Zero-Data-Loss</Badge>
				</div>
				<p class="text-xs text-ink-muted">
					Connect internal drives, external USB disks, network NAS shares, or container volumes into UMH Virtual File System
				</p>
			</div>
		</div>

		<div class="flex items-center gap-2 self-end sm:self-auto">
			<Button variant="ghost" size="sm" onclick={() => (isCollapsed = !isCollapsed)}>
				{#if isCollapsed}
					<svg class="w-4 h-4 mr-1 text-accent" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 9l-7 7-7-7" />
					</svg>
					Show Guide
				{:else}
					<svg class="w-4 h-4 mr-1 text-accent" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5 15l7-7 7 7" />
					</svg>
					Hide Guide
				{/if}
			</Button>

			<Button variant="primary" size="sm" onclick={onOpenEnroll}>
				<svg class="w-4 h-4 mr-1.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v16m8-8H4" />
				</svg>
				Enroll Device Now
			</Button>
		</div>
	</div>

	{#if !isCollapsed}
		<div class="flex flex-col gap-5 pt-2 border-t border-edge relative z-10 animate-in fade-in duration-150">
			<!-- Platform Tabs -->
			<div class="flex flex-wrap items-center gap-2">
				<button
					type="button"
					onclick={() => (activePlatform = 'windows')}
					class="px-3.5 py-1.5 rounded-lg text-xs font-medium transition-all flex items-center gap-2 {activePlatform === 'windows'
						? 'bg-accent text-accent-ink shadow-sm'
						: 'bg-surface-elevated text-ink-muted hover:text-ink hover:bg-surface-inset'}"
				>
					<svg class="w-4 h-4" viewBox="0 0 24 24" fill="currentColor">
						<path d="M0 3.449L9.75 2.1v9.451H0m10.949-9.602L24 0v11.4H10.949M0 12.6h9.75v9.451L0 20.699M10.949 12.6H24V24l-12.9-1.801"/>
					</svg>
					Windows (Local / USB / Mapped)
				</button>

				<button
					type="button"
					onclick={() => (activePlatform = 'linux')}
					class="px-3.5 py-1.5 rounded-lg text-xs font-medium transition-all flex items-center gap-2 {activePlatform === 'linux'
						? 'bg-accent text-accent-ink shadow-sm'
						: 'bg-surface-elevated text-ink-muted hover:text-ink hover:bg-surface-inset'}"
				>
					<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9.75 17L9 20l-1 1h8l-1-1-.75-3M3 13h18M5 17h14a2 2 0 002-2V5a2 2 0 00-2-2H5a2 2 0 00-2 2v10a2 2 0 002 2z" />
					</svg>
					Linux / Raspberry Pi
				</button>

				<button
					type="button"
					onclick={() => (activePlatform = 'docker')}
					class="px-3.5 py-1.5 rounded-lg text-xs font-medium transition-all flex items-center gap-2 {activePlatform === 'docker'
						? 'bg-accent text-accent-ink shadow-sm'
						: 'bg-surface-elevated text-ink-muted hover:text-ink hover:bg-surface-inset'}"
				>
					<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 11H5m14 0a2 2 0 012 2v6a2 2 0 01-2 2H5a2 2 0 01-2-2v-6a2 2 0 012-2m14 0V9a2 2 0 00-2-2M5 11V9a2 2 0 012-2m0 0V5a2 2 0 012-2h6a2 2 0 012 2v2M7 7h10" />
					</svg>
					Docker & Podman Containers
				</button>

				<button
					type="button"
					onclick={() => (activePlatform = 'nas')}
					class="px-3.5 py-1.5 rounded-lg text-xs font-medium transition-all flex items-center gap-2 {activePlatform === 'nas'
						? 'bg-accent text-accent-ink shadow-sm'
						: 'bg-surface-elevated text-ink-muted hover:text-ink hover:bg-surface-inset'}"
				>
					<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5 12h14M5 12a2 2 0 01-2-2V6a2 2 0 012-2h14a2 2 0 012 2v4a2 2 0 01-2 2M5 12a2 2 0 00-2 2v4a2 2 0 002 2h14a2 2 0 002-2v-4a2 2 0 00-2-2m-2-4h.01M17 16h.01" />
					</svg>
					NAS / Network SMB & NFS
				</button>

				<button
					type="button"
					onclick={() => (activePlatform = 'cloud')}
					class="px-3.5 py-1.5 rounded-lg text-xs font-medium transition-all flex items-center gap-2 {activePlatform === 'cloud'
						? 'bg-accent text-accent-ink shadow-sm'
						: 'bg-surface-elevated text-ink-muted hover:text-ink hover:bg-surface-inset'}"
				>
					<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M3 15a4 4 0 004 4h9a5 5 0 10-.1-9.999 5.002 5.002 0 10-9.78 2.096A4.001 4.001 0 003 15z" />
					</svg>
					Cloud Storage (R2 / S3 / Drive)
				</button>

				<button
					type="button"
					onclick={() => (activePlatform = 'federation')}
					class="px-3.5 py-1.5 rounded-lg text-xs font-medium transition-all flex items-center gap-2 {activePlatform === 'federation'
						? 'bg-accent text-accent-ink shadow-sm'
						: 'bg-surface-elevated text-ink-muted hover:text-ink hover:bg-surface-inset'}"
				>
					<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 18h.01M8 21h8a2 2 0 002-2V5a2 2 0 00-2-2H8a2 2 0 00-2 2v14a2 2 0 002 2z" />
					</svg>
					Remote Laptops &amp; Mobile
				</button>
			</div>

			<!-- Tab Content -->
			<div class="rounded-xl border border-edge bg-surface-inset p-4 text-xs leading-relaxed text-ink-secondary">
				{#if activePlatform === 'windows'}
					<div class="flex flex-col gap-3">
						<h4 class="font-semibold text-ink flex items-center gap-2 text-sm">
							<span class="w-2 h-2 rounded-full bg-accent"></span>
							Onboarding Drives & Folders on Windows
						</h4>
						<ol class="list-decimal list-inside space-y-1.5 text-ink-secondary ml-1">
							<li><strong class="text-ink">Internal Secondary Hard Drives:</strong> Locate your media volume in Windows Explorer (e.g. <code class="text-accent bg-surface-elevated px-1.5 py-0.5 rounded font-mono">D:\Media</code> or <code class="text-accent bg-surface-elevated px-1.5 py-0.5 rounded font-mono">E:\Movies</code>).</li>
							<li><strong class="text-ink">External USB Hard Drives & Flash Drives:</strong> Plug in the drive, open "This PC" to note the assigned drive letter (e.g. <code class="text-accent bg-surface-elevated px-1.5 py-0.5 rounded font-mono">F:\</code> or <code class="text-accent bg-surface-elevated px-1.5 py-0.5 rounded font-mono">G:\USB_Media</code>), and set Storage Class to <em>RemovableUsb</em>.</li>
							<li><strong class="text-ink">User Folders:</strong> You can enroll user library directories such as <code class="text-accent bg-surface-elevated px-1.5 py-0.5 rounded font-mono">C:\Users\YourName\Videos</code>.</li>
							<li><strong class="text-ink">Click "Enroll Storage Root":</strong> Enter an intuitive display name (e.g. "Main 4K Movies"), paste the path, and choose your access mode (Read-Write or Read-Only Lock).</li>
						</ol>
						<div class="p-2.5 rounded-lg bg-emerald-500/10 border border-emerald-500/25 text-emerald-700 dark:text-emerald-300 flex items-center gap-2 text-[11px]">
							<svg class="w-4 h-4 flex-shrink-0" fill="none" stroke="currentColor" viewBox="0 0 24 24">
								<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 12l2 2 4-4m5.618-4.016A11.955 11.955 0 0112 2.944a11.955 11.955 0 01-8.618 3.04A12.02 12.02 0 003 9c0 5.591 3.824 10.29 9 11.622 5.176-1.332 9-6.03 9-11.622 0-1.042-.133-2.052-.382-3.016z" />
							</svg>
							<span><strong>Strict Physical Containment:</strong> UMH operates with non-destructive indexers. Your original files are never deleted or modified. System directories (<code class="bg-emerald-500/20 px-1 rounded font-mono">C:\Windows</code>, <code class="bg-emerald-500/20 px-1 rounded font-mono">Program Files</code>) are prohibited.</span>
						</div>
					</div>

				{:else if activePlatform === 'linux'}
					<div class="flex flex-col gap-3">
						<h4 class="font-semibold text-ink flex items-center gap-2 text-sm">
							<span class="w-2 h-2 rounded-full bg-status-warning"></span>
							Onboarding Filesystem Mounts on Linux / Raspberry Pi
						</h4>
						<ol class="list-decimal list-inside space-y-1.5 text-ink-secondary ml-1">
							<li><strong class="text-ink">Verify Mount Point:</strong> Run <code class="text-status-warning bg-surface-elevated px-1.5 py-0.5 rounded font-mono">lsblk</code> or <code class="text-status-warning bg-surface-elevated px-1.5 py-0.5 rounded font-mono">df -h</code> to identify your storage mount path (e.g. <code class="text-accent bg-surface-elevated px-1.5 py-0.5 rounded font-mono">/mnt/storage</code> or <code class="text-accent bg-surface-elevated px-1.5 py-0.5 rounded font-mono">/media/pi/Seagate4TB</code>).</li>
							<li><strong class="text-ink">File Permissions:</strong> Ensure the UMH daemon user has read permissions (<code class="text-status-warning bg-surface-elevated px-1.5 py-0.5 rounded font-mono">chmod -R a+rX /mnt/storage</code>).</li>
							<li><strong class="text-ink">Permanent Mounting:</strong> Add USB and secondary drives to <code class="text-status-warning bg-surface-elevated px-1.5 py-0.5 rounded font-mono">/etc/fstab</code> using UUIDs for automatic mounting on reboot.</li>
							<li><strong class="text-ink">Enroll Root:</strong> Click "Enroll Storage Root", provide the canonical path (e.g. <code class="text-accent bg-surface-elevated px-1.5 py-0.5 rounded font-mono">/mnt/storage/media</code>), and start scanning.</li>
						</ol>
					</div>

				{:else if activePlatform === 'docker'}
					<div class="flex flex-col gap-3">
						<h4 class="font-semibold text-ink flex items-center gap-2 text-sm">
							<span class="w-2 h-2 rounded-full bg-status-info"></span>
							Container Volume Mapping (Docker & Podman)
						</h4>
						<p class="text-ink-secondary">
							When UMH runs inside a container, host directories must be volume-mounted into the container's virtual filesystem:
						</p>
						<pre class="bg-surface border border-edge rounded-lg p-3 text-[11px] font-mono text-accent overflow-x-auto"># In docker-compose.yml under umh-host services:
volumes:
  - /data/host:/data             # SQLite DB and encryption keys
  - /path/to/host/media:/storage # Map host media directory to /storage inside container

# Or via CLI:
podman run -d -p 8080:8080 -v "/mnt/media:/storage:ro" universalmediahub/host:latest</pre>
						<p class="text-ink-muted">
							Inside UMH Storage Studio, enroll the internal path: <code class="text-accent bg-surface-elevated px-1.5 py-0.5 rounded font-mono">/storage</code>.
						</p>
					</div>

				{:else if activePlatform === 'nas'}
					<div class="flex flex-col gap-3">
						<h4 class="font-semibold text-ink flex items-center gap-2 text-sm">
							<span class="w-2 h-2 rounded-full bg-accent"></span>
							Network Attached Storage (Synology, TrueNAS, QNAP, SMB/NFS)
						</h4>
						<ol class="list-decimal list-inside space-y-1.5 text-ink-secondary ml-1">
							<li><strong class="text-ink">Windows Mapped Drive:</strong> In Windows Explorer, map your SMB share (e.g. <code class="text-accent bg-surface-elevated px-1.5 py-0.5 rounded font-mono">\\192.168.1.100\Media</code>) to drive letter <code class="text-accent bg-surface-elevated px-1.5 py-0.5 rounded font-mono">Z:\</code>. Enroll <code class="text-accent bg-surface-elevated px-1.5 py-0.5 rounded font-mono">Z:\</code> as Storage Class <em>NetworkShare</em>.</li>
							<li><strong class="text-ink">Linux NFS / CIFS Mount:</strong> Mount your NAS share into <code class="text-accent bg-surface-elevated px-1.5 py-0.5 rounded font-mono">/mnt/nas</code> via <code class="text-status-warning bg-surface-elevated px-1.5 py-0.5 rounded font-mono">mount -t cifs //nas/share /mnt/nas -o username=...</code>.</li>
							<li><strong class="text-ink">Bandwidth & Streaming:</strong> UMH automatically accounts for network latency and throttles intensive scrubbing when playback streams are active.</li>
						</ol>
					</div>

				{:else if activePlatform === 'cloud'}
					<div class="flex flex-col gap-3">
						<h4 class="font-semibold text-ink flex items-center gap-2 text-sm">
							<span class="w-2 h-2 rounded-full bg-accent"></span>
							Cloud Storage (Cloudflare R2 Free 10GB, S3, Backblaze B2, Google Drive, WebDAV)
						</h4>
						<ol class="list-decimal list-inside space-y-1.5 text-ink-secondary ml-1">
							<li><strong class="text-ink">Cloudflare R2 (Free Tier 10 GB / Zero Egress):</strong> Configure an <code class="text-accent bg-surface-elevated px-1.5 py-0.5 rounded font-mono">rclone</code> remote targeting your Cloudflare R2 S3 endpoint (or AWS S3 / Backblaze B2 / Google Drive / OneDrive).</li>
							<li><strong class="text-ink">Mount Into Host VFS:</strong> Run <code class="text-status-warning bg-surface-elevated px-1.5 py-0.5 rounded font-mono">rclone mount r2:my-media Z:\CloudMedia --vfs-cache-mode full</code> (Windows) or <code class="text-status-warning bg-surface-elevated px-1.5 py-0.5 rounded font-mono">/mnt/cloud</code> (Linux). WebDAV servers can also be mapped directly as a Windows/Linux drive.</li>
							<li><strong class="text-ink">Click "Enroll Device Now → Browse Folders":</strong> Pick the mounted cloud directory and choose Storage Class <em>NetworkShare</em>. Every app streams, searches, and syncs it transparently.</li>
						</ol>
					</div>

				{:else if activePlatform === 'federation'}
					<div class="flex flex-col gap-3">
						<h4 class="font-semibold text-ink flex items-center gap-2 text-sm">
							<span class="w-2 h-2 rounded-full bg-emerald-400"></span>
							Remote PCs, Laptops, Servers &amp; Mobile Devices
						</h4>
						<ol class="list-decimal list-inside space-y-1.5 text-ink-secondary ml-1">
							<li><strong class="text-ink">Remote Laptop / Desktop / VPS Storage:</strong> Run <code class="text-status-warning bg-surface-elevated px-1.5 py-0.5 rounded font-mono">umh-host --role StorageNode --bind 0.0.0.0:8080 --pair-token &lt;SECRET&gt;</code> on that machine, then click <strong>Pair Remote Node</strong> in the Federation section below (works over LAN, Tailscale, or <code class="font-mono">umh-relay</code>).</li>
							<li><strong class="text-ink">Phones &amp; Tablets:</strong> Install the UMH Mobile app, sign in to your Hub domain once, and turn on <strong>Background Photo Auto-Backup</strong> inside <strong>Profile</strong> or upload files in <strong>Files</strong> so mobile photos &amp; videos sync directly into an enrolled root.</li>
						</ol>
					</div>
				{/if}
			</div>

			<!-- Admin Auth Callout if Unauthenticated -->
			{#if !auth.isAdmin}
				<div class="p-3.5 rounded-xl border border-amber-500/35 bg-amber-500/10 flex flex-col sm:flex-row items-start sm:items-center justify-between gap-3 text-xs">
					<div class="flex items-center gap-2.5 text-amber-800 dark:text-amber-300">
						<svg class="w-5 h-5 flex-shrink-0 text-status-warning" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z" />
						</svg>
						<div>
							<strong class="text-ink">Administrator Access Required:</strong>
							<span class="ml-1">
								{#if auth.bootstrapPending}
									Enrolling storage roots requires host administrator permissions. Redeem your first-time setup token (found in <code class="bg-amber-500/20 px-1 rounded font-mono">data/setup_token.txt</code>) or sign in to enroll devices.
								{:else}
									Enrolling storage roots requires host administrator permissions. Sign in with your administrator account to enroll devices.
								{/if}
							</span>
						</div>
					</div>

					<div class="flex items-center gap-2 self-end sm:self-auto flex-shrink-0">
						{#if auth.bootstrapPending && onOpenBootstrap}
							<Button variant="primary" size="sm" onclick={onOpenBootstrap}>
								Redeem Setup Token
							</Button>
						{/if}
						{#if onOpenLogin}
							<Button variant="secondary" size="sm" onclick={onOpenLogin}>
								Sign In
							</Button>
						{/if}
					</div>
				</div>
			{/if}
		</div>
	{/if}
</Card>
