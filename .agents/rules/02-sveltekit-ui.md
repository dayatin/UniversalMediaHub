---
trigger: glob
globs: ["apps/web/**/*"]
---

# SvelteKit Web UI Rules

1. **Svelte 5 Runes & Stores:** Write components using Svelte 5 runes (`$state`, `$derived`, `$effect`, `$props`) aligned with existing stores in `apps/web/src/lib/stores/`. Never leak old Svelte 4 `export let` or uncleaned window listeners.
2. **Cinema Aesthetic & Accessibility:** Default to Dark/OLED cinema styling, preserve all 17 themes with verified **WCAG 2.1 AA (`>= 4.5:1`)** contrast tokens, wire `use:focusTrap` and `aria-label` on interactive controls/modals, and honor `prefers-reduced-motion`.
3. **Single Search Bar & Clean Navigation:** Never render duplicate search inputs or redundant navigation rails across `Header.svelte`, `Sidebar.svelte`, and sub-views (`MediaDashboard`, `FileExplorer`, `PlatformHub`).
4. **Dynamic Build & Origin Awareness:** Never hardcode stale static version strings (e.g. `v0.1.0`) or `Embedded SPA` labels when running from an external origin such as Cloudflare Pages (`*.pages.dev`) or custom domains—render runtime version/origin state dynamically from server telemetry and `window.location`.
5. **Verification Gate:** Every edit under `apps/web/` MUST pass `npm run check`, `npm run test`, and `npm run build`.
