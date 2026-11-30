<script lang="ts">
	import { auth } from '$lib/stores/auth.svelte';
	import Card from '$lib/components/Card.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import Button from '$lib/components/Button.svelte';
	import PinModal from './PinModal.svelte';
	import type { Profile } from '$lib/types/auth';

	interface Props {
		isOpen: boolean;
		onClose: () => void;
	}

	let { isOpen, onClose }: Props = $props();

	let selectedProfile = $state<Profile | null>(null);
	let isPinModalOpen = $state(false);
	let pinError = $state<string | null>(null);
	let isSwitching = $state(false);

	async function selectProfile(profile: Profile) {
		if (profile.id === auth.activeProfile?.id) {
			onClose();
			return;
		}

		if (profile.has_pin) {
			selectedProfile = profile;
			pinError = null;
			isPinModalOpen = true;
		} else {
			try {
				isSwitching = true;
				await auth.switchProfile({ profile_id: profile.id });
				onClose();
			} catch (err: any) {
				// Handled in store
			} finally {
				isSwitching = false;
			}
		}
	}

	async function handlePinSubmit(pin: string) {
		if (!selectedProfile) return;
		try {
			isSwitching = true;
			pinError = null;
			await auth.switchProfile({ profile_id: selectedProfile.id, pin });
			isPinModalOpen = false;
			selectedProfile = null;
			onClose();
		} catch (err: any) {
			pinError = err.message || 'Incorrect PIN. Try again.';
		} finally {
			isSwitching = false;
		}
	}

	function handlePinCancel() {
		isPinModalOpen = false;
		selectedProfile = null;
		pinError = null;
	}
</script>

{#if isOpen}
	<div class="fixed inset-0 z-40 flex items-center justify-center p-4 bg-black/80 backdrop-blur-md animate-in fade-in duration-200">
		<div class="w-full max-w-lg rounded-2xl border border-gray-800 bg-gray-900 p-6 sm:p-8 shadow-2xl flex flex-col gap-6">
			<!-- Header -->
			<div class="flex items-center justify-between pb-4 border-b border-gray-800">
				<div>
					<h2 class="text-xl font-bold text-white tracking-tight">Who's Watching?</h2>
					<p class="text-xs text-gray-400">Select a profile to switch library preferences and watch history</p>
				</div>
				<button
					type="button"
					onclick={onClose}
					aria-label="Close profile switcher"
					class="p-1.5 rounded-lg text-gray-400 hover:text-white hover:bg-gray-800 transition-colors"
				>
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
					</svg>
				</button>
			</div>

			<!-- Profiles Grid -->
			<div class="grid grid-cols-2 sm:grid-cols-3 gap-4 py-2">
				{#each auth.account?.profiles || [] as profile}
					{@const isActive = profile.id === auth.activeProfile?.id}
					<button
						type="button"
						onclick={() => selectProfile(profile)}
						disabled={isSwitching}
						class="flex flex-col items-center gap-3 p-4 rounded-xl border transition-all text-center group {isActive
							? 'bg-blue-600/10 border-blue-500/50 shadow-md shadow-blue-500/10'
							: 'bg-gray-800/40 border-gray-800 hover:border-gray-700 hover:bg-gray-800/80 hover:scale-[1.02]'}"
					>
						<!-- Avatar -->
						<div class="relative">
							<div class="w-16 h-16 rounded-2xl bg-gradient-to-tr from-blue-600 to-indigo-500 flex items-center justify-center text-xl font-bold text-white shadow-md group-hover:shadow-blue-500/20">
								{profile.name.charAt(0).toUpperCase()}
							</div>
							{#if profile.has_pin}
								<div class="absolute -bottom-1 -right-1 w-6 h-6 rounded-full bg-gray-900 border border-gray-700 flex items-center justify-center text-amber-400">
									<svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
										<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 15v2m-6 4h12a2 2 0 002-2v-6a2 2 0 00-2-2H6a2 2 0 00-2 2v6a2 2 0 002 2zm10-10V7a4 4 0 00-8 0v4h8z" />
									</svg>
								</div>
							{/if}
						</div>

						<!-- Name & Badges -->
						<div class="flex flex-col items-center gap-1">
							<span class="text-sm font-semibold text-white tracking-tight group-hover:text-blue-400 transition-colors">
								{profile.name}
							</span>
							<div class="flex items-center gap-1">
								{#if profile.is_admin}
									<Badge variant="info" size="sm">Admin</Badge>
								{/if}
								{#if profile.max_age_rating}
									<Badge variant="neutral" size="sm">Max {profile.max_age_rating}+</Badge>
								{/if}
								{#if isActive}
									<Badge variant="success" size="sm">Active</Badge>
								{/if}
							</div>
						</div>
					</button>
				{/each}
			</div>

			<!-- Footer -->
			<div class="flex items-center justify-between pt-4 border-t border-gray-800">
				<Button variant="ghost" onclick={onClose}>Close</Button>
				<Button variant="danger" onclick={() => auth.logout()}>Sign Out</Button>
			</div>
		</div>
	</div>
{/if}

<PinModal
	isOpen={isPinModalOpen}
	profileName={selectedProfile?.name || ''}
	error={pinError}
	loading={isSwitching}
	onSuccess={handlePinSubmit}
	onCancel={handlePinCancel}
/>
