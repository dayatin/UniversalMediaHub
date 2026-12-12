/**
 * Helpers for the Storage Studio "Add Remote Device" (`StorageAgent`) onboarding wizard (`Subphase 3.1.3`).
 */

export interface AgentPairingTicketResponse {
	pair_code: string;
	hub_device_id: string;
	hub_visual_fingerprint: string;
	hub_endpoint_url: string;
	issued_at_sec: number;
	expires_at_sec: number;
	consumed: boolean;
}

export interface EnrolledAgentSummary {
	agent_device_id: string;
	agent_name: string;
	agent_visual_fingerprint: string;
	advertise_endpoint?: string | null;
	transport: {
		mode: 'noise_x25519' | 'tailscale_mtls';
		session_key_id?: string;
		tailnet_fqdn?: string;
	};
	watched_roots: Array<{ root_id: string; root_name: string }>;
	tracked_files: number;
	enrolled_at_sec: number;
	last_seen_sec: number;
}

export interface AgentCommandOptions {
	hubUrl: string;
	pairCode: string;
	watchDir?: string;
	nodeName?: string;
	useTailscaleMtls?: boolean;
}

export interface AgentInstallCommands {
	powershell: string;
	bash: string;
	docker: string;
}

const DEFAULT_SCRIPT_BASE_URL =
	'https://raw.githubusercontent.com/dayatin/UniversalMediaHub/master/packaging/agent';

/**
 * Strips shell control characters & quotes so user-supplied folder/name inputs remain single-argument safe.
 */
export function sanitizeCliArg(raw: string): string {
	return raw.replace(/[\r\n\0`$|;&<>"]/g, '').trim();
}

function escapePosixSingleQuoted(raw: string): string {
	return `'${sanitizeCliArg(raw).replace(/'/g, `'\\''`)}'`;
}

function escapePowerShellSingleQuoted(raw: string): string {
	return `'${sanitizeCliArg(raw).replace(/'/g, `''`)}'`;
}

/**
 * Encodes an `umh://agent-enroll?...` URI rendered into the wizard QR code.
 */
export function buildAgentConnectUri(
	ticket: Pick<
		AgentPairingTicketResponse,
		'pair_code' | 'hub_endpoint_url' | 'hub_visual_fingerprint'
	>,
	nodeName?: string
): string {
	const hub = sanitizeCliArg(ticket.hub_endpoint_url).replace(/\/+$/, '');
	const params = new URLSearchParams({
		hub,
		code: ticket.pair_code,
		fp: ticket.hub_visual_fingerprint
	});
	const cleanName = nodeName ? sanitizeCliArg(nodeName) : '';
	if (cleanName) {
		params.set('name', cleanName);
	}
	return `umh://agent-enroll?${params.toString()}`;
}

/**
 * Generates 1-line copyable PowerShell, Bash (Linux/macOS), and Docker commands
 * pre-populated with the active Hub URL and 5-minute `XXXX-XXXX` pairing code.
 */
export function buildAgentOnboardingCommands(opts: AgentCommandOptions): AgentInstallCommands {
	const cleanHub = sanitizeCliArg(opts.hubUrl).replace(/\/+$/, '') || 'http://127.0.0.1:8080';
	const cleanCode = sanitizeCliArg(opts.pairCode).toUpperCase();
	const watchWin = sanitizeCliArg(opts.watchDir || '') || 'D:\\Media';
	const watchPosix = sanitizeCliArg(opts.watchDir || '') || '$HOME/Media';
	const cleanName = sanitizeCliArg(opts.nodeName || '');
	const mtls = Boolean(opts.useTailscaleMtls);

	const psExtra = [
		cleanName ? `-NodeName ${escapePowerShellSingleQuoted(cleanName)}` : '',
		mtls ? '-TailscaleMtls' : ''
	]
		.filter(Boolean)
		.join(' ');

	const powershell = `irm ${DEFAULT_SCRIPT_BASE_URL}/install-umh-agent.ps1 -OutFile $env:TEMP\\install-umh-agent.ps1; & $env:TEMP\\install-umh-agent.ps1 -HubUrl ${escapePowerShellSingleQuoted(cleanHub)} -PairCode ${escapePowerShellSingleQuoted(cleanCode)} -WatchDir ${escapePowerShellSingleQuoted(watchWin)}${psExtra ? ` ${psExtra}` : ''}`;

	const bashExtra = [
		cleanName ? `--name ${escapePosixSingleQuoted(cleanName)}` : '',
		mtls ? '--tailscale-mtls' : ''
	]
		.filter(Boolean)
		.join(' ');

	const bash = `curl -fsSL ${DEFAULT_SCRIPT_BASE_URL}/install-umh-agent.sh | bash -s -- --hub ${escapePosixSingleQuoted(cleanHub)} --code ${escapePosixSingleQuoted(cleanCode)} --watch ${escapePosixSingleQuoted(watchPosix)}${bashExtra ? ` ${bashExtra}` : ''}`;

	const dockerWatchHost = sanitizeCliArg(opts.watchDir || '') || '/srv/media';
	const dockerExtra = [
		cleanName ? `-e UMH_NODE_NAME=${escapePosixSingleQuoted(cleanName)}` : '',
		mtls ? '-e UMH_AGENT_TAILSCALE_MTLS=true' : ''
	]
		.filter(Boolean)
		.join(' ');

	const docker = `docker run -d --name umh-agent --restart unless-stopped -p 8091:8091 -v ${escapePosixSingleQuoted(`${dockerWatchHost}:/media:ro`)} -e UMH_ROLE=StorageAgent -e UMH_HUB_URL=${escapePosixSingleQuoted(cleanHub)} -e UMH_AGENT_PAIR_CODE=${escapePosixSingleQuoted(cleanCode)} -e UMH_AGENT_WATCH_DIRS=/media${dockerExtra ? ` ${dockerExtra}` : ''} ghcr.io/dayatin/umh-host:latest`;

	return { powershell, bash, docker };
}

/**
 * Formats remaining validity in `MM:SS` for the 5-minute pairing code countdown badge.
 */
export function formatPairingCountdown(expiresAtSec: number, nowSec: number): string {
	const rem = Math.max(0, Math.floor(expiresAtSec - nowSec));
	const m = Math.floor(rem / 60);
	const s = rem % 60;
	return `${m.toString().padStart(2, '0')}:${s.toString().padStart(2, '0')}`;
}
