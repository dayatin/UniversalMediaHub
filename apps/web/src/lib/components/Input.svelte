<script lang="ts">
	interface Props {
		type?: string;
		placeholder?: string;
		value?: string;
		label?: string;
		error?: string;
		disabled?: boolean;
		required?: boolean;
		id?: string;
		name?: string;
		class?: string;
		oninput?: (event: Event) => void;
		onchange?: (event: Event) => void;
	}

	let {
		type = 'text',
		placeholder = '',
		value = $bindable(''),
		label,
		error,
		disabled = false,
		required = false,
		id = `input-${Math.random().toString(36).substring(2, 9)}`,
		name,
		class: className = '',
		oninput,
		onchange
	}: Props = $props();
</script>

<div class="flex flex-col gap-1.5 w-full">
	{#if label}
		<label for={id} class="text-xs font-medium text-ink-secondary">
			{label}
			{#if required}
				<span class="text-status-danger">*</span>
			{/if}
		</label>
	{/if}
	<input
		{id}
		{name}
		{type}
		{placeholder}
		{disabled}
		{required}
		bind:value
		{oninput}
		{onchange}
		class="h-10 px-3.5 rounded-lg bg-surface border {error
			? 'border-status-danger focus:border-status-danger focus:ring-status-danger/20'
			: 'border-edge focus:border-accent focus:ring-accent/20'} text-sm text-ink placeholder-ink-muted transition-colors focus:outline-none focus:ring-2 disabled:opacity-50 disabled:cursor-not-allowed {className}"
	/>
	{#if error}
		<p class="text-xs text-status-danger">{error}</p>
	{/if}
</div>
