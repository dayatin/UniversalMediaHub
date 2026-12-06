<script lang="ts">
	import { auth } from '$lib/stores/auth.svelte';
	import Card from '$lib/components/Card.svelte';
	import Input from '$lib/components/Input.svelte';
	import Button from '$lib/components/Button.svelte';

	interface Props {
		onSuccess?: () => void;
		onCancel?: () => void;
		onSwitchToLogin?: () => void;
	}

	let { onSuccess, onCancel, onSwitchToLogin }: Props = $props();

	let token = $state('');
	let username = $state('admin');
	let password = $state('');
	let confirmPassword = $state('');
	let profileName = $state('Owner');
	let errorMessage = $state<string | null>(null);

	async function handleSubmit(e: SubmitEvent) {
		e.preventDefault();
		if (!token.trim()) {
			errorMessage = 'Please provide the single-use setup bootstrap token';
			return;
		}
		if (!username.trim()) {
			errorMessage = 'Username cannot be blank';
			return;
		}
		if (password.length < 8) {
			errorMessage = 'Password must be at least 8 characters long';
			return;
		}
		if (password !== confirmPassword) {
			errorMessage = 'Passwords do not match';
			return;
		}

		errorMessage = null;
		try {
			await auth.bootstrap({
				token: token.trim(),
				username: username.trim(),
				password,
				profile_name: profileName.trim() || 'Owner'
			});
			if (onSuccess) {
				onSuccess();
			}
		} catch (err: any) {
			errorMessage = err.message || 'Bootstrap token redemption failed. Token may be expired or already used.';
		}
	}
</script>

<Card class="w-full max-w-lg mx-auto p-6 sm:p-8 flex flex-col gap-6 shadow-2xl border-edge bg-surface/95 backdrop-blur-xl">
	<!-- Header -->
	<div class="flex flex-col gap-2 text-center items-center">
		<div class="w-12 h-12 rounded-xl bg-gradient-to-tr from-amber-500 to-orange-500 flex items-center justify-center text-white shadow-lg shadow-amber-500/20 mb-1">
			<svg class="w-6 h-6" fill="none" stroke="currentColor" viewBox="0 0 24 24">
				<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15 7a2 2 0 012 2m4 0a6 6 0 01-7.743 5.743L11 17H9v2H7v2H4a1 1 0 01-1-1v-2.586a1 1 0 01.293-.707l5.964-5.964A6 6 0 1121 9z" />
			</svg>
		</div>
		<h2 class="text-2xl font-bold tracking-tight text-ink">Initial Host Setup Wizard</h2>
		<p class="text-xs text-ink-muted">Redeem your one-time bootstrap token (FR-IAM-001) to create the primary SuperAdmin account</p>
	</div>

	<!-- Info Banner -->
	<div class="rounded-lg bg-accent/10 border border-accent/30 p-3 text-xs text-ink-secondary flex items-start gap-2.5">
		<svg class="w-4 h-4 text-accent flex-shrink-0 mt-0.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
			<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
		</svg>
		<span>
			Find the one-time setup token in the host terminal log or <code class="bg-surface-elevated border border-edge px-1 py-0.5 rounded text-accent font-mono">data/setup_token.txt</code> (automatically deleted once redeemed).
		</span>
	</div>

	{#if !auth.bootstrapPending}
		<div class="rounded-lg bg-amber-500/10 border border-amber-500/35 p-3 text-xs text-amber-800 dark:text-amber-200 flex flex-col sm:flex-row sm:items-center justify-between gap-2.5">
			<span>This host already has a SuperAdmin account initialized. Sign in with your existing credentials instead.</span>
			{#if onSwitchToLogin}
				<Button type="button" variant="primary" size="sm" onclick={onSwitchToLogin}>
					Switch to Sign In
				</Button>
			{/if}
		</div>
	{/if}

	<!-- Error Alert -->
	{#if errorMessage}
		<div class="rounded-lg bg-red-500/10 border border-red-500/35 p-3 text-xs text-red-700 dark:text-red-300 flex flex-col gap-2">
			<div class="flex items-center gap-2">
				<svg class="w-4 h-4 flex-shrink-0" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 8v4m0 4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
				</svg>
				<span>{errorMessage}</span>
			</div>
			{#if onSwitchToLogin && errorMessage.toLowerCase().includes('already been completed')}
				<div class="pt-1">
					<Button type="button" variant="secondary" size="sm" onclick={onSwitchToLogin}>
						Sign In with Existing Admin Account →
					</Button>
				</div>
			{/if}
		</div>
	{/if}

	<!-- Form -->
	<form onsubmit={handleSubmit} class="flex flex-col gap-4">
		<Input
			label="Bootstrap Setup Token"
			placeholder="Paste single-use 256-bit token..."
			required={true}
			bind:value={token}
			disabled={auth.isLoading}
		/>

		<div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
			<Input
				label="SuperAdmin Username"
				placeholder="admin"
				required={true}
				bind:value={username}
				disabled={auth.isLoading}
			/>

			<Input
				label="Master Profile Name"
				placeholder="Owner"
				required={true}
				bind:value={profileName}
				disabled={auth.isLoading}
			/>
		</div>

		<div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
			<Input
				label="SuperAdmin Password"
				type="password"
				placeholder="Min. 8 characters"
				required={true}
				bind:value={password}
				disabled={auth.isLoading}
			/>

			<Input
				label="Confirm Password"
				type="password"
				placeholder="Repeat password"
				required={true}
				bind:value={confirmPassword}
				disabled={auth.isLoading}
			/>
		</div>

		<div class="flex items-center gap-3 pt-2">
			{#if onCancel}
				<Button type="button" variant="ghost" onclick={onCancel} disabled={auth.isLoading}>
					Cancel
				</Button>
			{/if}
			<Button
				type="submit"
				variant="primary"
				size="lg"
				class="flex-1"
				loading={auth.isLoading}
			>
				Complete Host Setup
			</Button>
		</div>
	</form>
</Card>
