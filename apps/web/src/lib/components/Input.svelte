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
		<label for={id} class="text-xs font-medium text-gray-300">
			{label}
			{#if required}
				<span class="text-red-400">*</span>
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
		class="h-10 px-3.5 rounded-lg bg-gray-900 border {error
			? 'border-red-500 focus:border-red-500 focus:ring-red-500/20'
			: 'border-gray-800 focus:border-blue-500 focus:ring-blue-500/20'} text-sm text-gray-100 placeholder-gray-500 transition-colors focus:outline-none focus:ring-2 disabled:opacity-50 disabled:cursor-not-allowed {className}"
	/>
	{#if error}
		<p class="text-xs text-red-400">{error}</p>
	{/if}
</div>
