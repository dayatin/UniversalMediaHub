/**
 * Reusable Svelte action trapping keyboard Tab focus within open modal dialogs
 * and restoring previous focus cleanly on close (WCAG 2.1 AA / ARIA Dialog pattern).
 */
export interface FocusTrapOptions {
	onClose?: () => void;
	initialFocusSelector?: string;
}

const FOCUSABLE_SELECTOR = [
	'a[href]',
	'button:not([disabled])',
	'input:not([disabled]):not([type="hidden"])',
	'select:not([disabled])',
	'textarea:not([disabled])',
	'[tabindex]:not([tabindex="-1"])'
].join(', ');

export function getFocusableElements(container: HTMLElement): HTMLElement[] {
	return Array.from(container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)).filter((el) => {
		const style = typeof window !== 'undefined' ? window.getComputedStyle(el) : null;
		return !style || (style.display !== 'none' && style.visibility !== 'hidden');
	});
}

export function focusTrap(node: HTMLElement, options: FocusTrapOptions = {}) {
	let currentOptions = options;
	const previouslyFocused =
		typeof document !== 'undefined' ? (document.activeElement as HTMLElement | null) : null;

	function focusInitial() {
		if (currentOptions.initialFocusSelector) {
			const preferred = node.querySelector<HTMLElement>(currentOptions.initialFocusSelector);
			if (preferred) {
				preferred.focus();
				return;
			}
		}
		const focusables = getFocusableElements(node);
		if (focusables.length > 0) {
			focusables[0].focus();
		} else {
			if (!node.hasAttribute('tabindex')) {
				node.setAttribute('tabindex', '-1');
			}
			node.focus();
		}
	}

	function handleKeydown(event: KeyboardEvent) {
		if (event.key === 'Escape' && currentOptions.onClose) {
			event.stopPropagation();
			currentOptions.onClose();
			return;
		}
		if (event.key !== 'Tab') return;

		const focusables = getFocusableElements(node);
		if (focusables.length === 0) {
			event.preventDefault();
			node.focus();
			return;
		}

		const first = focusables[0];
		const last = focusables[focusables.length - 1];
		const active = document.activeElement as HTMLElement | null;

		if (event.shiftKey) {
			if (!active || active === first || !node.contains(active)) {
				event.preventDefault();
				last.focus();
			}
		} else if (!active || active === last || !node.contains(active)) {
			event.preventDefault();
			first.focus();
		}
	}

	const rafId =
		typeof requestAnimationFrame === 'function'
			? requestAnimationFrame(() => focusInitial())
			: setTimeout(() => focusInitial(), 0);

	node.addEventListener('keydown', handleKeydown);

	return {
		update(newOptions: FocusTrapOptions = {}) {
			currentOptions = newOptions;
		},
		destroy() {
			if (typeof cancelAnimationFrame === 'function' && typeof rafId === 'number') {
				cancelAnimationFrame(rafId);
			}
			node.removeEventListener('keydown', handleKeydown);
			if (previouslyFocused && typeof previouslyFocused.focus === 'function') {
				previouslyFocused.focus();
			}
		}
	};
}
