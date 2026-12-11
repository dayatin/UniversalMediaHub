<script lang="ts">
	import { storageApi } from '$lib/api/storage';
	import { adminApi } from '$lib/api/admin';
	import { toast } from '$lib/stores/toast.svelte';
	import Button from '$lib/components/Button.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import { focusTrap } from '$lib/actions/focusTrap';
	import type {
		AclPermission,
		AclPrincipalType,
		RootAclGrant,
		StorageRootView
	} from '$lib/types/storage';
	import type { AdminUserView } from '$lib/types/admin';

	interface Props {
		root: StorageRootView | null;
		isOpen: boolean;
		onClose: () => void;
	}

	let { root, isOpen, onClose }: Props = $props();

	let grants = $state<RootAclGrant[]>([]);
	let users = $state<AdminUserView[]>([]);
	let isLoading = $state<boolean>(false);
	let isSaving = $state<boolean>(false);

	let principalType = $state<AclPrincipalType>('account');
	let principalId = $state<string>('');
	let permission = $state<AclPermission>('read_only');

	$effect(() => {
		if (isOpen && root) {
			void loadData(root.root_id);
		}
	});

	async function loadData(rootId: string) {
		isLoading = true;
		try {
			const [aclList, userList] = await Promise.all([
				storageApi.listRootAcls(rootId),
				adminApi.listUsers().catch(() => [])
			]);
			grants = aclList;
			users = userList;
			if (!principalId && principalType === 'account' && userList.length > 0) {
				const nonSuper = userList.find((u) => u.role !== 'super_admin') ?? userList[0];
				principalId = nonSuper.id;
			}
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to load ACLs', msg);
		} finally {
			isLoading = false;
		}
	}

	function resolvePrincipalLabel(g: RootAclGrant): string {
		if (g.principal_type === 'account') {
			const match = users.find((u) => u.id === g.principal_id);
			return match ? `${match.username} (${match.role})` : g.principal_id;
		}
		return `role:${g.principal_id}`;
	}

	function permissionBadgeVariant(p: AclPermission): 'success' | 'warning' | 'danger' {
		switch (p) {
			case 'read_write':
				return 'success';
			case 'read_only':
				return 'warning';
			case 'none':
				return 'danger';
		}
	}

	async function handleSaveGrant(e: Event) {
		e.preventDefault();
		if (!root || !principalId.trim()) return;
		isSaving = true;
		try {
			await storageApi.upsertRootAcl(root.root_id, {
				principal_type: principalType,
				principal_id: principalId.trim(),
				permission
			});
			toast.success('ACL Updated', `Updated access policy on "${root.name}"`);
			await loadData(root.root_id);
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to update ACL', msg);
		} finally {
			isSaving = false;
		}
	}

	async function handleUpdatePermission(grant: RootAclGrant, nextPerm: AclPermission) {
		if (!root) return;
		isSaving = true;
		try {
			await storageApi.upsertRootAcl(root.root_id, {
				principal_type: grant.principal_type,
				principal_id: grant.principal_id,
				permission: nextPerm
			});
			await loadData(root.root_id);
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to update permission', msg);
		} finally {
			isSaving = false;
		}
	}

	async function handleDeleteGrant(grant: RootAclGrant) {
		if (!root) return;
		isSaving = true;
		try {
			await storageApi.deleteRootAcl(root.root_id, grant.principal_type, grant.principal_id);
			toast.success('ACL Grant Removed', 'Access rule removed');
			await loadData(root.root_id);
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to remove ACL grant', msg);
		} finally {
			isSaving = false;
		}
	}
</script>

{#if isOpen && root}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-fade-in"
		role="dialog"
		aria-modal="true"
		aria-label={`Storage ACL editor for ${root.name}`}
		use:focusTrap={{ onClose }}
	>
		<div class="w-full max-w-2xl bg-surface border border-edge rounded-2xl p-6 shadow-2xl space-y-5 max-h-[90vh] overflow-y-auto">
			<div class="flex items-start justify-between gap-4 border-b border-edge pb-4">
				<div>
					<h3 class="text-base font-bold text-ink">Access Control List — {root.name}</h3>
					<p class="text-xs text-ink-muted mt-0.5 font-mono">{root.canonical_host_path}</p>
				</div>
				<button
					type="button"
					class="text-xs text-ink-muted hover:text-ink px-2 py-1 rounded-lg"
					onclick={onClose}
				>
					Close
				</button>
			</div>

			<div class="p-3 rounded-xl bg-surface-inset border border-edge text-xs text-ink-muted leading-relaxed">
				Per-account grants override role defaults. Once any ACL grant exists on the Hub, non-SuperAdmin users without an explicit grant receive <strong class="text-ink">None (403 Forbidden)</strong> on files, media listings, thumbnails, and streams from this root.
			</div>

			<!-- Add / Update Grant Form -->
			<form class="grid grid-cols-1 sm:grid-cols-4 gap-3 items-end bg-surface-inset p-4 rounded-xl border border-edge" onsubmit={handleSaveGrant}>
				<div>
					<label class="block text-[11px] font-medium text-ink-secondary mb-1" for="acl-principal-type">Principal Type</label>
					<select
						id="acl-principal-type"
						bind:value={principalType}
						onchange={() => {
							principalId = principalType === 'role' ? 'standard_user' : users[0]?.id ?? '';
						}}
						class="w-full px-2.5 py-2 bg-surface-elevated border border-edge rounded-xl text-xs text-ink"
					>
						<option value="account">Account</option>
						<option value="role">Role</option>
					</select>
				</div>

				<div>
					<label class="block text-[11px] font-medium text-ink-secondary mb-1" for="acl-principal-id">Target Principal</label>
					{#if principalType === 'role'}
						<select
							id="acl-principal-id"
							bind:value={principalId}
							class="w-full px-2.5 py-2 bg-surface-elevated border border-edge rounded-xl text-xs text-ink"
						>
							<option value="standard_user">StandardUser</option>
							<option value="guest_user">GuestUser</option>
							<option value="host_admin">HostAdmin</option>
						</select>
					{:else if users.length > 0}
						<select
							id="acl-principal-id"
							bind:value={principalId}
							class="w-full px-2.5 py-2 bg-surface-elevated border border-edge rounded-xl text-xs text-ink"
						>
							{#each users as u (u.id)}
								<option value={u.id}>{u.username} ({u.role})</option>
							{/each}
						</select>
					{:else}
						<input
							id="acl-principal-id"
							type="text"
							required
							bind:value={principalId}
							placeholder="acc_..."
							class="w-full px-2.5 py-2 bg-surface-elevated border border-edge rounded-xl text-xs text-ink"
						/>
					{/if}
				</div>

				<div>
					<label class="block text-[11px] font-medium text-ink-secondary mb-1" for="acl-permission">Permission</label>
					<select
						id="acl-permission"
						bind:value={permission}
						class="w-full px-2.5 py-2 bg-surface-elevated border border-edge rounded-xl text-xs text-ink"
					>
						<option value="read_write">ReadWrite</option>
						<option value="read_only">ReadOnly</option>
						<option value="none">None (Deny)</option>
					</select>
				</div>

				<Button type="submit" variant="primary" size="sm" loading={isSaving}>
					Apply Grant
				</Button>
			</form>

			<!-- Active Grants Table -->
			{#if isLoading}
				<div class="py-6 text-center text-xs text-ink-muted">Loading root ACL grants...</div>
			{:else if grants.length === 0}
				<div class="py-6 text-center text-xs text-ink-muted border border-dashed border-edge rounded-xl">
					No explicit ACL grants configured for this root yet.
				</div>
			{:else}
				<div class="border border-edge rounded-xl overflow-hidden">
					<table class="w-full text-left text-xs">
						<thead class="bg-surface-inset text-ink-muted uppercase tracking-wider border-b border-edge">
							<tr>
								<th class="py-2.5 px-3">Principal</th>
								<th class="py-2.5 px-3">Type</th>
								<th class="py-2.5 px-3">Permission</th>
								<th class="py-2.5 px-3 text-right">Action</th>
							</tr>
						</thead>
						<tbody class="divide-y divide-edge">
							{#each grants as grant (grant.grant_id)}
								<tr>
									<td class="py-2.5 px-3 font-medium text-ink">{resolvePrincipalLabel(grant)}</td>
									<td class="py-2.5 px-3 text-ink-muted font-mono">{grant.principal_type}</td>
									<td class="py-2.5 px-3">
										<div class="flex items-center gap-2">
											<Badge variant={permissionBadgeVariant(grant.permission)} size="sm">
												{grant.permission}
											</Badge>
											<select
												aria-label={`Permission for ${grant.principal_id}`}
												value={grant.permission}
												disabled={isSaving}
												onchange={(e) => {
													const next = (e.currentTarget as HTMLSelectElement).value as AclPermission;
													void handleUpdatePermission(grant, next);
												}}
												class="px-2 py-1 bg-surface-elevated border border-edge rounded-lg text-[11px] text-ink"
											>
												<option value="read_write">ReadWrite</option>
												<option value="read_only">ReadOnly</option>
												<option value="none">None</option>
											</select>
										</div>
									</td>
									<td class="py-2.5 px-3 text-right">
										<Button
											variant="danger"
											size="sm"
											disabled={isSaving}
											onclick={() => void handleDeleteGrant(grant)}
										>
											Remove
										</Button>
									</td>
								</tr>
							{/each}
						</tbody>
					</table>
				</div>
			{/if}
		</div>
	</div>
{/if}
