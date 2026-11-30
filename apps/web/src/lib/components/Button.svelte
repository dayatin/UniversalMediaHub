<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		variant?: 'primary' | 'secondary' | 'danger' | 'ghost' | 'outline';
		size?: 'sm' | 'md' | 'lg';
		disabled?: boolean;
		loading?: boolean;
		class?: string;
		title?: string;
		ariaLabel?: string;
		type?: 'button' | 'submit' | 'reset';
		onclick?: (event: MouseEvent) => void;
		children?: Snippet;
	}

	let {
		variant = 'primary',
		size = 'md',
		disabled = false,
		loading = false,
		class: className = '',
		title,
		ariaLabel,
		type = 'button',
		onclick,
		children
	}: Props = $props();

	const baseClasses =
		'inline-flex items-center justify-center font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-blue-500 focus-visible:ring-offset-2 focus-visible:ring-offset-[#090d16] disabled:opacity-50 disabled:pointer-events-none rounded-lg select-none';

	const sizeClasses = {
		sm: 'h-8 px-3 text-xs gap-1.5',
		md: 'h-10 px-4 text-sm gap-2',
		lg: 'h-12 px-6 text-base gap-2.5'
	};

	const variantClasses = {
		primary: 'bg-blue-600 hover:bg-blue-500 text-white shadow-sm shadow-blue-500/20 active:bg-blue-700',
		secondary: 'bg-gray-800 hover:bg-gray-700 text-gray-200 border border-gray-700 active:bg-gray-800',
		danger: 'bg-red-600 hover:bg-red-500 text-white shadow-sm shadow-red-500/20 active:bg-red-700',
		ghost: 'hover:bg-gray-800/60 text-gray-300 hover:text-white',
		outline: 'border border-gray-700 hover:bg-gray-800/50 text-gray-200'
	};
</script>

<button
	{type}
	{title}
	aria-label={ariaLabel}
	disabled={disabled || loading}
	{onclick}
	class="{baseClasses} {sizeClasses[size]} {variantClasses[variant]} {className}"
>
	{#if loading}
		<svg
			class="animate-spin -ml-0.5 h-4 w-4 text-current"
			xmlns="http://www.w3.org/2000/svg"
			fill="none"
			viewBox="0 0 24 24"
		>
			<circle class="opacity-25" cx="12" cy="12" r="10" stroke="currentColor" stroke-width="4"></circle>
			<path
				class="opacity-75"
				fill="currentColor"
				d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4zm2 5.291A7.962 7.962 0 014 12H0c0 3.042 1.135 5.824 3 7.938l3-2.647z"
			></path>
		</svg>
	{/if}
	{#if children}
		{@render children()}
	{/if}
</button>
