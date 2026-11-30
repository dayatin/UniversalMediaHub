/**
 * Svelte 5 Runes Reactive Toast Notification Store.
 * Conforms to NFR-ACC-001, NFR-ACC-003.
 */

export type ToastVariant = 'info' | 'success' | 'warning' | 'error';

export interface ToastItem {
	id: string;
	title: string;
	message?: string;
	variant: ToastVariant;
	durationMs: number;
}

class ToastStore {
	toasts = $state<ToastItem[]>([]);

	public add(toast: Omit<ToastItem, 'id' | 'durationMs'> & { durationMs?: number }) {
		const id = `toast-${Date.now()}-${Math.random().toString(36).substring(2, 7)}`;
		const durationMs = toast.durationMs ?? 4000;

		const item: ToastItem = {
			id,
			title: toast.title,
			message: toast.message,
			variant: toast.variant,
			durationMs
		};

		this.toasts = [...this.toasts, item];

		if (durationMs > 0) {
			setTimeout(() => {
				this.remove(id);
			}, durationMs);
		}

		return id;
	}

	public remove(id: string) {
		this.toasts = this.toasts.filter((t) => t.id !== id);
	}

	public clear() {
		this.toasts = [];
	}

	public info(title: string, message?: string) {
		return this.add({ title, message, variant: 'info' });
	}

	public success(title: string, message?: string) {
		return this.add({ title, message, variant: 'success' });
	}

	public warning(title: string, message?: string) {
		return this.add({ title, message, variant: 'warning' });
	}

	public error(title: string, message?: string) {
		return this.add({ title, message, variant: 'error', durationMs: 6000 });
	}

	public danger(title: string, message?: string) {
		return this.error(title, message);
	}
}

export const toast = new ToastStore();
